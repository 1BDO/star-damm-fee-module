use anchor_lang::prelude::*;
use crate::constants::*;
use crate::error::*;
use crate::state::*;

#[derive(Accounts)]
pub struct UpdatePolicy<'info> {
    /// Policy creator (must be signer)
    #[account(
        mut,
        constraint = policy.creator == creator.key() @ FeeModuleError::Unauthorized
    )]
    pub creator: Signer<'info>,
    
    /// Policy configuration account
    #[account(mut)]
    pub policy: Account<'info, PolicyAccount>,
}

pub fn handler(
    ctx: Context<UpdatePolicy>,
    investor_fee_share_bps: Option<u16>,
    daily_cap_lamports: Option<Option<u64>>,
    min_payout_lamports: Option<u64>,
) -> Result<()> {
    let policy = &mut ctx.accounts.policy;
    
    // Update investor fee share if provided
    if let Some(new_fee_share) = investor_fee_share_bps {
        require!(
            new_fee_share <= MAX_INVESTOR_FEE_SHARE_BPS,
            FeeModuleError::InvalidInvestorFeeShareBps
        );
        policy.investor_fee_share_bps = new_fee_share;
    }
    
    // Update daily cap if provided
    if let Some(new_daily_cap) = daily_cap_lamports {
        policy.daily_cap_lamports = new_daily_cap;
    }
    
    // Update minimum payout if provided
    if let Some(new_min_payout) = min_payout_lamports {
        policy.min_payout_lamports = new_min_payout;
    }
    
    msg!("Policy updated successfully");
    msg!("Creator: {}", policy.creator);
    msg!("Investor fee share: {} bps", policy.investor_fee_share_bps);
    
    // Emit policy update event
    emit!(PolicyUpdatedEvent {
        investor_fee_share_bps,
        daily_cap_lamports,
        min_payout_lamports,
    });
    
    Ok(())
}