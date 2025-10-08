use anchor_lang::prelude::*;

#[error_code]
pub enum FeeModuleError {
    #[msg("Invalid PDA derivation")]
    InvalidPDA,
    
    #[msg("Invalid investor fee share basis points")]
    InvalidInvestorFeeShareBps,
    
    #[msg("Invalid tick range or spacing")]
    InvalidTickRange,
    
    #[msg("Pool configuration does not support quote-only fee accrual")]
    InvalidPoolConfiguration,
    
    #[msg("Base fees detected - quote-only enforcement failed")]
    BaseFeesDetected,
    
    #[msg("Distribution window not elapsed")]
    DistributionWindowNotElapsed,
    
    #[msg("Invalid Streamflow stream data")]
    InvalidStreamflowData,
    
    #[msg("Mathematical overflow in distribution calculation")]
    MathOverflow,
    
    #[msg("Insufficient quote fees for distribution")]
    InsufficientQuoteFees,
    
    #[msg("Invalid investor stream info")]
    InvalidInvestorStreamInfo,
    
    #[msg("Unauthorized - creator only")]
    Unauthorized,
    
    #[msg("System is paused")]
    SystemPaused,
    
    #[msg("Invalid pagination data")]
    InvalidPagination,
    
    #[msg("Daily cap exceeded")]
    DailyCapExceeded,
    
    #[msg("Invalid position index")]
    InvalidPositionIndex,
    
    #[msg("Quote mint validation failed")]
    QuoteMintValidationFailed,
    
    #[msg("Distribution already completed for this page")]
    DistributionAlreadyCompleted,
}
