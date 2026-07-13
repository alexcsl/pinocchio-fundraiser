use pinocchio::{error::ProgramError, AccountView};

/// Per contributor accounting, same layout as the Anchor version minus the 8 byte discriminator
///
/// Reached through its `[b"contributor", fundraiser, contributor]` PDA seeds
/// See [`crate::state::Fundraiser`] for why no discriminator is stored
#[repr(C)]
pub struct Contributor {
    amount: [u8; 8],
}

impl Contributor {
    pub const LEN: usize = core::mem::size_of::<Self>();
    pub const SEED: &'static [u8] = b"contributor";

    pub fn amount(&self) -> u64 {
        u64::from_le_bytes(self.amount)
    }

    pub fn set_amount(&mut self, amount: u64) {
        self.amount = amount.to_le_bytes();
    }

    pub fn load(account: &AccountView) -> Result<&Self, ProgramError> {
        if !account.owned_by(&crate::ID) {
            return Err(ProgramError::InvalidAccountOwner);
        }
        if account.data_len() != Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }
        // SAFETY: see `Fundraiser::load`
        Ok(unsafe { &*(account.borrow_unchecked().as_ptr() as *const Self) })
    }

    // see Fundraiser::load_mut
    #[allow(clippy::mut_from_ref)]
    pub fn load_mut(account: &AccountView) -> Result<&mut Self, ProgramError> {
        if !account.owned_by(&crate::ID) {
            return Err(ProgramError::InvalidAccountOwner);
        }
        if account.data_len() != Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }
        // SAFETY: see `Fundraiser::load_mut`
        Ok(unsafe { &mut *(account.borrow_unchecked_mut().as_mut_ptr() as *mut Self) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout() {
        assert_eq!(Contributor::LEN, 8);
        assert_eq!(core::mem::align_of::<Contributor>(), 1);
    }
}
