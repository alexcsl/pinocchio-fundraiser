pub mod check_contributions;
pub mod contribute;
pub mod initialize;
pub mod refund;

use pinocchio::{error::ProgramError, AccountView, Address};

/// Checks that `vault` is the canonical associated token account of (`wallet`, `mint`)
/// All instructions must use the same vault so the target and refund math stays sound
pub(crate) fn check_canonical_ata(
    vault: &AccountView,
    wallet: &Address,
    mint: &Address,
) -> Result<(), ProgramError> {
    let (expected, _) = Address::try_find_program_address(
        &[
            wallet.as_ref(),
            pinocchio_token::ID.as_ref(),
            mint.as_ref(),
        ],
        &pinocchio_associated_token_account::ID,
    )
    .ok_or(ProgramError::InvalidSeeds)?;

    if vault.address() != &expected {
        return Err(ProgramError::InvalidAccountData);
    }
    Ok(())
}
