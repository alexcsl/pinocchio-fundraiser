use pinocchio::{
    cpi::{Seed, Signer},
    error::ProgramError,
    sysvars::{clock::Clock, rent::Rent, Sysvar},
    AccountView, Address, ProgramResult,
};
use pinocchio_associated_token_account::instructions::CreateIdempotent;
use pinocchio_system::instructions::CreateAccount;
use pinocchio_token::state::Mint;

use crate::{constants::MIN_AMOUNT_TO_RAISE, errors::FundraiserError, state::Fundraiser};

/// Accounts:
///   0. `[WRITE, SIGNER]` maker
///   1. `[]`              mint_to_raise
///   2. `[WRITE]`         fundraiser PDA `[b"fundraiser", maker]`
///   3. `[WRITE]`         vault (ATA of fundraiser for mint_to_raise)
///   4. `[]`              system program
///   5. `[]`              token program
///   6. `[]`              associated token program
///
/// Data: amount (u64 LE) + duration in days (u8)
pub fn process(accounts: &[AccountView], data: &[u8]) -> ProgramResult {
    let [maker, mint_to_raise, fundraiser, vault, system_program, token_program, _associated_token_program] =
        accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };

    if data.len() != 9 {
        return Err(ProgramError::InvalidInstructionData);
    }
    let amount = u64::from_le_bytes(data[0..8].try_into().unwrap());
    let duration = data[8];

    if !maker.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }

    let decimals = Mint::from_account_view(mint_to_raise)?.decimals();

    // parity with the Anchor version, minimum raise target of 3^decimals
    let min_amount = MIN_AMOUNT_TO_RAISE
        .checked_pow(decimals as u32)
        .ok_or(FundraiserError::InvalidAmount)?;
    if amount <= min_amount {
        return Err(FundraiserError::InvalidAmount.into());
    }

    let (fundraiser_pda, bump) =
        Address::try_find_program_address(&[Fundraiser::SEED, maker.address().as_ref()], &crate::ID)
            .ok_or(ProgramError::InvalidSeeds)?;
    if fundraiser.address() != &fundraiser_pda {
        return Err(ProgramError::InvalidSeeds);
    }
    if fundraiser.data_len() != 0 {
        return Err(ProgramError::AccountAlreadyInitialized);
    }

    let bump_seed = [bump];
    let seeds = [
        Seed::from(Fundraiser::SEED),
        Seed::from(maker.address().as_array()),
        Seed::from(&bump_seed),
    ];
    CreateAccount {
        from: maker,
        to: fundraiser,
        lamports: Rent::get()?.try_minimum_balance(Fundraiser::LEN)?,
        space: Fundraiser::LEN as u64,
        owner: &crate::ID,
    }
    .invoke_signed(&[Signer::from(&seeds)])?;

    // the ATA program checks that vault is the canonical ATA of the fundraiser
    // idempotent so a pre created vault cannot block initialization
    CreateIdempotent {
        funding_account: maker,
        account: vault,
        wallet: fundraiser,
        mint: mint_to_raise,
        system_program,
        token_program,
    }
    .invoke()?;

    let state = Fundraiser::load_mut(fundraiser)?;
    state.set_maker(maker.address().as_array());
    state.set_mint_to_raise(mint_to_raise.address().as_array());
    state.set_amount_to_raise(amount);
    state.set_current_amount(0);
    state.set_time_started(Clock::get()?.unix_timestamp);
    state.set_duration(duration);
    state.set_bump(bump);

    Ok(())
}
