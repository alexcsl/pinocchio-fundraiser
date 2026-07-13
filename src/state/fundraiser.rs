use pinocchio::{error::ProgramError, AccountView};

/// Fundraiser account, same layout as the Anchor version minus the 8 byte discriminator
///
/// No discriminator is stored because the account is always reached through its
/// `[b"fundraiser", maker]` PDA seeds, which already fix the account type
/// The exact length check in `load` is a second guard
///
/// Every multi byte field is a little endian byte array so the struct has
/// alignment 1 and can be cast straight from the account data slice
#[repr(C)]
pub struct Fundraiser {
    maker: [u8; 32],
    mint_to_raise: [u8; 32],
    amount_to_raise: [u8; 8],
    current_amount: [u8; 8],
    time_started: [u8; 8],
    duration: u8,
    bump: u8,
}

impl Fundraiser {
    pub const LEN: usize = core::mem::size_of::<Self>();
    pub const SEED: &'static [u8] = b"fundraiser";

    pub fn maker(&self) -> &[u8; 32] {
        &self.maker
    }

    pub fn set_maker(&mut self, maker: &[u8; 32]) {
        self.maker = *maker;
    }

    pub fn mint_to_raise(&self) -> &[u8; 32] {
        &self.mint_to_raise
    }

    pub fn set_mint_to_raise(&mut self, mint: &[u8; 32]) {
        self.mint_to_raise = *mint;
    }

    pub fn amount_to_raise(&self) -> u64 {
        u64::from_le_bytes(self.amount_to_raise)
    }

    pub fn set_amount_to_raise(&mut self, amount: u64) {
        self.amount_to_raise = amount.to_le_bytes();
    }

    pub fn current_amount(&self) -> u64 {
        u64::from_le_bytes(self.current_amount)
    }

    pub fn set_current_amount(&mut self, amount: u64) {
        self.current_amount = amount.to_le_bytes();
    }

    pub fn time_started(&self) -> i64 {
        i64::from_le_bytes(self.time_started)
    }

    pub fn set_time_started(&mut self, time: i64) {
        self.time_started = time.to_le_bytes();
    }

    pub fn duration(&self) -> u8 {
        self.duration
    }

    pub fn set_duration(&mut self, duration: u8) {
        self.duration = duration;
    }

    pub fn bump(&self) -> u8 {
        self.bump
    }

    pub fn set_bump(&mut self, bump: u8) {
        self.bump = bump;
    }

    pub fn load(account: &AccountView) -> Result<&Self, ProgramError> {
        if !account.owned_by(&crate::ID) {
            return Err(ProgramError::InvalidAccountOwner);
        }
        if account.data_len() != Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }
        // SAFETY: owner and length checked above and the struct is repr(C) with alignment 1
        // the SVM is single threaded and the caller must not hold a mutable borrow of this account
        Ok(unsafe { &*(account.borrow_unchecked().as_ptr() as *const Self) })
    }

    // account data lives behind the runtime's raw pointer, not in the reference itself
    // this is the usual pinocchio zero copy pattern
    #[allow(clippy::mut_from_ref)]
    pub fn load_mut(account: &AccountView) -> Result<&mut Self, ProgramError> {
        if !account.owned_by(&crate::ID) {
            return Err(ProgramError::InvalidAccountOwner);
        }
        if account.data_len() != Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }
        // SAFETY: same as `load`, the caller must not hold any other borrow of this account
        Ok(unsafe { &mut *(account.borrow_unchecked_mut().as_mut_ptr() as *mut Self) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout() {
        assert_eq!(Fundraiser::LEN, 90);
        assert_eq!(core::mem::align_of::<Fundraiser>(), 1);
    }

    #[test]
    fn roundtrip() {
        let mut f = Fundraiser {
            maker: [0; 32],
            mint_to_raise: [0; 32],
            amount_to_raise: [0; 8],
            current_amount: [0; 8],
            time_started: [0; 8],
            duration: 0,
            bump: 0,
        };
        f.set_maker(&[7; 32]);
        f.set_amount_to_raise(30_000_000);
        f.set_current_amount(123);
        f.set_time_started(-5);
        f.set_duration(7);
        f.set_bump(254);
        assert_eq!(f.maker(), &[7; 32]);
        assert_eq!(f.amount_to_raise(), 30_000_000);
        assert_eq!(f.current_amount(), 123);
        assert_eq!(f.time_started(), -5);
        assert_eq!(f.duration(), 7);
        assert_eq!(f.bump(), 254);
    }
}
