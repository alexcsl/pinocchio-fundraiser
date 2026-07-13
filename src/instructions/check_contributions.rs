use pinocchio::{
    cpi::{Seed, Signer},
    error::ProgramError,
    AccountView, Address, ProgramResult,
};
use pinocchio_associated_token_account::instructions::CreateIdempotent;
use pinocchio_token::{instructions::Transfer, state::TokenAccount};

use crate::{errors::FundraiserError, instructions::check_canonical_ata, state::Fundraiser};

/// Accounts:
///   0. `[WRITE, SIGNER]` maker
///   1. `[]`              mint_to_raise
///   2. `[WRITE]`         fundraiser PDA `[b"fundraiser", maker]` (closed to maker)
///   3. `[WRITE]`         vault (ATA of fundraiser for mint_to_raise)
///   4. `[WRITE]`         maker_ata (ATA of maker for mint_to_raise, created if needed)
///   5. `[]`              token program
///   6. `[]`              system program
///   7. `[]`              associated token program
pub fn process(accounts: &[AccountView]) -> ProgramResult {
    let [maker, mint_to_raise, fundraiser, vault, maker_ata, token_program, system_program, _associated_token_program] =
        accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };

    if !maker.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }

    // copy the fields out so no reference into account data lives across the CPIs and the close
    let (amount_to_raise, bump) = {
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

        (state.amount_to_raise(), state.bump())
    };

    check_canonical_ata(vault, fundraiser.address(), mint_to_raise.address())?;
    let vault_amount = TokenAccount::from_account_view(vault)?.amount();

    if vault_amount < amount_to_raise {
        return Err(FundraiserError::TargetNotMet.into());
    }

    CreateIdempotent {
        funding_account: maker,
        account: maker_ata,
        wallet: maker,
        mint: mint_to_raise,
        system_program,
        token_program,
    }
    .invoke()?;

    let bump_seed = [bump];
    let seeds = [
        Seed::from(Fundraiser::SEED),
        Seed::from(maker.address().as_array()),
        Seed::from(&bump_seed),
    ];
    Transfer {
        from: vault,
        to: maker_ata,
        authority: fundraiser,
        amount: vault_amount,
    }
    .invoke_signed(&[Signer::from(&seeds)])?;

    // close the fundraiser and send its rent back to the maker
    maker.set_lamports(
        maker
            .lamports()
            .checked_add(fundraiser.lamports())
            .ok_or(ProgramError::ArithmeticOverflow)?,
    );
    fundraiser.close()?;

    Ok(())
}
