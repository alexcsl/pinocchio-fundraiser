#![no_std]

use pinocchio::{address::declare_id, error::ProgramError, AccountView, Address, ProgramResult};

pub mod constants;
pub mod errors;
pub mod instructions;
pub mod state;

declare_id!("38wNcA1owjZS1nrSG6GveNrw47ztjpLjbHJxvnqEisxV");

// entrypoint macros only exist in the sbf build so cargo test can link the lib normally
#[cfg(target_os = "solana")]
mod entrypoint {
    use pinocchio::{no_allocator, nostd_panic_handler, program_entrypoint};

    program_entrypoint!(super::process_instruction);
    no_allocator!();
    nostd_panic_handler!();
}

pub fn process_instruction(
    program_id: &Address,
    accounts: &[AccountView],
    instruction_data: &[u8],
) -> ProgramResult {
    if program_id != &ID {
        return Err(ProgramError::IncorrectProgramId);
    }

    // first byte picks the instruction, the rest is its payload
    let (discriminator, data) = instruction_data
        .split_first()
        .ok_or(ProgramError::InvalidInstructionData)?;

    match discriminator {
        0 => instructions::initialize::process(accounts, data),
        1 => instructions::contribute::process(accounts, data),
        2 => instructions::check_contributions::process(accounts),
        3 => instructions::refund::process(accounts),
        _ => Err(ProgramError::InvalidInstructionData),
    }
}
