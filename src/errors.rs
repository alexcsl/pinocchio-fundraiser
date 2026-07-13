use pinocchio::error::ProgramError;

#[derive(Clone, Copy, Debug)]
#[repr(u32)]
pub enum FundraiserError {
    /// The amount to raise has not been met
    TargetNotMet = 0,
    /// The amount to raise has been achieved
    TargetMet,
    /// The contribution is too big
    ContributionTooBig,
    /// The contribution is too small
    ContributionTooSmall,
    /// The maximum amount to contribute has been reached
    MaximumContributionsReached,
    /// The fundraiser has not ended yet
    FundraiserNotEnded,
    /// The fundraiser has ended
    FundraiserEnded,
    /// Invalid total amount
    InvalidAmount,
}

impl From<FundraiserError> for ProgramError {
    fn from(e: FundraiserError) -> Self {
        ProgramError::Custom(e as u32)
    }
}
