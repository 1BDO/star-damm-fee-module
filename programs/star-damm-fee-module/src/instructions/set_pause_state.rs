use anchor_lang::prelude::*;
use crate::error::*;
use crate::state::*;

#[derive(Accounts)]
pub struct SetPauseState<'info> {
    /// Policy creator (must be signer)
    #[account(
        constraint = policy.creator == creator.key() @ FeeModuleError::Unauthorized
    )]
    pub creator: Signer<'info>,
    
    /// Policy configuration account
    #[account(mut)]
    pub policy: Account<'info, PolicyAccount>,
}

pub fn handler(
    ctx: Context<SetPauseState>,
    paused: bool,
) -> Result<()> {
    let policy = &mut ctx.accounts.policy;
    policy.paused = paused;
    
    msg!("Distribution system {} successfully", 
        if paused { "paused" } else { "unpaused" }
    );
    
    Ok(())
}