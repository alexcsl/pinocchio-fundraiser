use pinocchio::{
    cpi::{Seed, Signer},
    error::ProgramError,
    sysvars::{clock::Clock, Sysvar},
    AccountView, Address, ProgramResult,
};
use pinocchio_token::{instructions::Transfer, state::TokenAccount};

use crate::{
    constants::SECONDS_TO_DAYS,
    errors::FundraiserError,
    instructions::check_canonical_ata,
    state::{Contributor, Fundraiser},
};

/// Accounts:
///   0. `[WRITE, SIGNER]` contributor
///   1. `[]`              maker
///   2. `[]`              mint_to_raise
///   3. `[WRITE]`         fundraiser PDA `[b"fundraiser", maker]`
///   4. `[WRITE]`         contributor_account PDA `[b"contributor", fundraiser, contributor]` (closed to contributor)
///   5. `[WRITE]`         contributor_ata (ATA of contributor for mint_to_raise)
///   6. `[WRITE]`         vault (ATA of fundraiser for mint_to_raise)
///   7. `[]`              token program
///   8. `[]`              system program
pub fn process(accounts: &[AccountView]) -> ProgramResult {
    let [contributor, maker, mint_to_raise, fundraiser, contributor_account, contributor_ata, vault, _token_program, _system_program] =
        accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };

    if !contributor.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }

    let (amount_to_raise, current_amount, time_started, duration, bump) = {
        let state = Fundraiser::load(fundraiser)?;

        let expected = Address::create_program_address(
            &[Fundraiser::SEED, maker.address().as_ref(), &[state.bump()]],
            &crate::ID,
        )
        .map_err(|_| ProgramError::InvalidSeeds)?;
        if fundraiser.address() != &expected || state.maker() != maker.address().as_array() {
            return Err(ProgramError::InvalidSeeds);
        }
        if state.mint_to_raise() != mint_to_raise.address().as_array() {
            return Err(ProgramError::InvalidAccountData);
        }

        (
            state.amount_to_raise(),
            state.current_amount(),
            state.time_started(),
            state.duration(),
            state.bump(),
        )
    };

    // refunds only after the fundraiser has ended, mirror of the contribute check
    let now = Clock::get()?.unix_timestamp;
    let deadline = time_started
        .checked_add(
            (duration as i64)
                .checked_mul(SECONDS_TO_DAYS)
                .ok_or(ProgramError::ArithmeticOverflow)?,
        )
        .ok_or(ProgramError::ArithmeticOverflow)?;
    if now < deadline {
        return Err(FundraiserError::FundraiserNotEnded.into());
    }

    check_canonical_ata(vault, fundraiser.address(), mint_to_raise.address())?;
    let vault_amount = TokenAccount::from_account_view(vault)?.amount();
    if vault_amount >= amount_to_raise {
        return Err(FundraiserError::TargetMet.into());
    }

    {
        let ata = TokenAccount::from_account_view(contributor_ata)?;
        if ata.mint() != mint_to_raise.address() || ata.owner() != contributor.address() {
            return Err(ProgramError::InvalidAccountData);
        }
    }

    let (contributor_pda, _) = Address::try_find_program_address(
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

    let refund_amount = Contributor::load(contributor_account)?.amount();

    let bump_seed = [bump];
    let seeds = [
        Seed::from(Fundraiser::SEED),
        Seed::from(maker.address().as_array()),
        Seed::from(&bump_seed),
    ];
    Transfer {
        from: vault,
        to: contributor_ata,
        authority: fundraiser,
        amount: refund_amount,
    }
    .invoke_signed(&[Signer::from(&seeds)])?;

    Fundraiser::load_mut(fundraiser)?.set_current_amount(
        current_amount
            .checked_sub(refund_amount)
            .ok_or(ProgramError::ArithmeticOverflow)?,
    );

    // close the contributor account and send its rent back to the contributor
    contributor.set_lamports(
        contributor
            .lamports()
            .checked_add(contributor_account.lamports())
            .ok_or(ProgramError::ArithmeticOverflow)?,
    );
    contributor_account.close()?;

    Ok(())
}
