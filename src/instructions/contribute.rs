use pinocchio::{
    cpi::{Seed, Signer},
    error::ProgramError,
    sysvars::{clock::Clock, rent::Rent, Sysvar},
    AccountView, Address, ProgramResult,
};
use pinocchio_system::instructions::CreateAccount;
use pinocchio_token::{
    instructions::Transfer,
    state::{Mint, TokenAccount},
};

use crate::{
    constants::{MAX_CONTRIBUTION_PERCENTAGE, PERCENTAGE_SCALER, SECONDS_TO_DAYS},
    errors::FundraiserError,
    instructions::check_canonical_ata,
    state::{Contributor, Fundraiser},
};

/// Accounts:
///   0. `[WRITE, SIGNER]` contributor
///   1. `[]`              mint_to_raise
///   2. `[WRITE]`         fundraiser PDA `[b"fundraiser", maker]`
///   3. `[WRITE]`         contributor_account PDA `[b"contributor", fundraiser, contributor]`
///   4. `[WRITE]`         contributor_ata (ATA of contributor for mint_to_raise)
///   5. `[WRITE]`         vault (ATA of fundraiser for mint_to_raise)
///   6. `[]`              token program
///   7. `[]`              system program
///
/// Data: amount (u64 LE)
pub fn process(accounts: &[AccountView], data: &[u8]) -> ProgramResult {
    let [contributor, mint_to_raise, fundraiser, contributor_account, contributor_ata, vault, _token_program, _system_program] =
        accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };

    if data.len() != 8 {
        return Err(ProgramError::InvalidInstructionData);
    }
    let amount = u64::from_le_bytes(data.try_into().unwrap());

    if !contributor.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }

    let fundraiser_state = Fundraiser::load_mut(fundraiser)?;

    let expected_fundraiser = Address::create_program_address(
        &[
            Fundraiser::SEED,
            fundraiser_state.maker(),
            &[fundraiser_state.bump()],
        ],
        &crate::ID,
    )
    .map_err(|_| ProgramError::InvalidSeeds)?;
    if fundraiser.address() != &expected_fundraiser {
        return Err(ProgramError::InvalidSeeds);
    }
    if fundraiser_state.mint_to_raise() != mint_to_raise.address().as_array() {
        return Err(ProgramError::InvalidAccountData);
    }

    // minimum contribution is one whole token of the raise mint
    // the Anchor check used 1^decimals which is always 1, so it never rejected anything
    let decimals = Mint::from_account_view(mint_to_raise)?.decimals();
    let min_contribution = 10u64
        .checked_pow(decimals as u32)
        .ok_or(FundraiserError::ContributionTooSmall)?;
    if amount < min_contribution {
        return Err(FundraiserError::ContributionTooSmall.into());
    }

    // a single contribution can be at most 10% of the target
    let max_contribution = fundraiser_state
        .amount_to_raise()
        .checked_mul(MAX_CONTRIBUTION_PERCENTAGE)
        .ok_or(ProgramError::ArithmeticOverflow)?
        / PERCENTAGE_SCALER;
    if amount > max_contribution {
        return Err(FundraiserError::ContributionTooBig.into());
    }

    // contributions only while the fundraiser is running
    // the Anchor check was inverted and only allowed contributing after the end
    let now = Clock::get()?.unix_timestamp;
    let deadline = fundraiser_state
        .time_started()
        .checked_add(
            (fundraiser_state.duration() as i64)
                .checked_mul(SECONDS_TO_DAYS)
                .ok_or(ProgramError::ArithmeticOverflow)?,
        )
        .ok_or(ProgramError::ArithmeticOverflow)?;
    if now >= deadline {
        return Err(FundraiserError::FundraiserEnded.into());
    }

    check_canonical_ata(vault, fundraiser.address(), mint_to_raise.address())?;
    {
        let ata = TokenAccount::from_account_view(contributor_ata)?;
        if ata.mint() != mint_to_raise.address() || ata.owner() != contributor.address() {
            return Err(ProgramError::InvalidAccountData);
        }
    }

    let (contributor_pda, contributor_bump) = Address::try_find_program_address(
        &[
            Contributor::SEED,
            fundraiser.address().as_ref(),
            contributor.address().as_ref(),
        ],
        &crate::ID,
    )
    .ok_or(ProgramError::InvalidSeeds)?;
    if contributor_account.address() != &contributor_pda {
        return Err(ProgramError::InvalidSeeds);
    }

    // create the contributor account on the first contribution
    if contributor_account.data_len() == 0 {
        let bump_seed = [contributor_bump];
        let seeds = [
            Seed::from(Contributor::SEED),
            Seed::from(fundraiser.address().as_array()),
            Seed::from(contributor.address().as_array()),
            Seed::from(&bump_seed),
        ];
        CreateAccount {
            from: contributor,
            to: contributor_account,
            lamports: Rent::get()?.try_minimum_balance(Contributor::LEN)?,
            space: Contributor::LEN as u64,
            owner: &crate::ID,
        }
        .invoke_signed(&[Signer::from(&seeds)])?;
    }

    let contributor_state = Contributor::load_mut(contributor_account)?;

    // one contributor can put in at most 10% of the target across all contributions
    let new_total = contributor_state
        .amount()
        .checked_add(amount)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    if new_total > max_contribution {
        return Err(FundraiserError::MaximumContributionsReached.into());
    }

    Transfer {
        from: contributor_ata,
        to: vault,
        authority: contributor,
        amount,
    }
    .invoke()?;

    fundraiser_state.set_current_amount(
        fundraiser_state
            .current_amount()
            .checked_add(amount)
            .ok_or(ProgramError::ArithmeticOverflow)?,
    );
    contributor_state.set_amount(new_total);

    Ok(())
}
