use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount};
use anchor_spl::associated_token::AssociatedToken;
use crate::constants::*;
use crate::error::*;
use crate::state::*;
use crate::pda_utils::*;

#[derive(Accounts)]
#[instruction(
    investor_fee_share_bps: u16,
    daily_cap_lamports: Option<u64>,
    min_payout_lamports: u64,
    tick_lower: i32,
    tick_upper: i32,
    position_index: u8,
)]
pub struct InitializeHonoraryPosition<'info> {
    #[account(mut)]
    pub initializer: Signer<'info>,
    
    /// CHECK: Vault reference for PDA derivation
    pub vault: AccountInfo<'info>,
    
    #[account(
        init_if_needed,
        payer = initializer,
        space = 8 + 32,
        seeds = [VAULT_SEED, vault.key().as_ref(), INVESTOR_FEE_POS_OWNER_SEED],
        bump
    )]
    /// CHECK: PDA owner account - uses standardized seeds
    pub investor_fee_position_owner_pda: AccountInfo<'info>,
    
     #[account(
        init,
        payer = initializer,
        space = 8 + HonoraryPositionAccount::LEN,
        seeds = [HONORARY_POS_SEED, pool.key().as_ref(), &[position_index]],
        bump
    )]
    pub honorary_position: Account<'info, HonoraryPositionAccount>,
    
    #[account(
        init_if_needed,
        payer = initializer,
        space = 8 + PolicyAccount::LEN,
        seeds = [POLICY_SEED, vault.key().as_ref()],
        bump
    )]
    pub policy: Account<'info, PolicyAccount>,
    
    /// CHECK: DAMM v2 pool account
    pub pool: AccountInfo<'info>,
    
    /// CHECK: Quote token mint
    pub quote_mint: AccountInfo<'info>,
    
    /// CHECK: Base token mint  
    pub base_mint: AccountInfo<'info>,
    
    #[account(
        init_if_needed,
        payer = initializer,
        associated_token::mint = quote_mint,
        associated_token::authority = investor_fee_position_owner_pda,
    )]
    pub program_quote_treasury: Account<'info, TokenAccount>,
    
    /// CHECK: DAMM v2 program
    pub damm_program: AccountInfo<'info>,
    
    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub rent: Sysvar<'info, Rent>,
}

pub fn handler(
    ctx: Context<InitializeHonoraryPosition>,
    investor_fee_share_bps: u16,
    daily_cap_lamports: Option<u64>,
    min_payout_lamports: u64,
    tick_lower: i32,
    tick_upper: i32,
    position_index: u8,
) -> Result<()> {
    // ADD PDA VALIDATION USING CENTRALIZED UTILS:
    let program_id = ctx.program_id;
    
    // Validate owner PDA derivation
    let (expected_owner_pda, owner_bump) = PdaUtils::derive_owner_pda(
        &ctx.accounts.vault.key(),
        &program_id
    );
    require!(
        ctx.accounts.investor_fee_position_owner_pda.key() == expected_owner_pda,
        FeeModuleError::InvalidPagination
    );
    
    // Validate policy PDA derivation
    let (expected_policy_pda, policy_bump) = PdaUtils::derive_policy_pda(
        &ctx.accounts.vault.key(),
        &program_id
    );
    require!(
        ctx.accounts.policy.key() == expected_policy_pda,
        FeeModuleError::InvalidPagination
    );
    
    // Validate honorary position PDA derivation
    let (expected_position_pda, position_bump) = PdaUtils::derive_honorary_position_pda(
        &ctx.accounts.pool.key(),
        position_index,
        &program_id
    );
    require!(
        ctx.accounts.honorary_position.key() == expected_position_pda,
        FeeModuleError::InvalidPagination
    );
    
    // Initialize honorary position account
    let honorary_position = &mut ctx.accounts.honorary_position;
    honorary_position.pool = ctx.accounts.pool.key();
    honorary_position.position = Pubkey::default(); // Will be set after DAMM v2 CPI
    honorary_position.owner_pda = ctx.accounts.investor_fee_position_owner_pda.key();
    honorary_position.quote_mint = ctx.accounts.quote_mint.key();
    honorary_position.base_mint = ctx.accounts.base_mint.key();
    honorary_position.accrues_quote_only = true;
    honorary_position.bump = position_bump; // USE DERIVED BUMP
    
    // Initialize or update policy
    let policy = &mut ctx.accounts.policy;
    policy.creator = ctx.accounts.initializer.key();
    policy.creator_quote_ata = Pubkey::default(); // Set during first distribution
    policy.investor_fee_share_bps = investor_fee_share_bps;
    policy.daily_cap_lamports = daily_cap_lamports;
    policy.min_payout_lamports = min_payout_lamports;
    policy.last_honorary_position = honorary_position.key();
    policy.bump = policy_bump; // USE DERIVED BUMP
    policy.paused = false;
    
    msg!("Honorary position initialized successfully");
    msg!("Owner PDA bump: {}", owner_bump);
    msg!("Policy PDA bump: {}", policy_bump);
    msg!("Position PDA bump: {}", position_bump);
    
    emit!(PositionInitializedEvent {
        pool: ctx.accounts.pool.key(),
        position: honorary_position.position,
        quote_mint: ctx.accounts.quote_mint.key(),
        tick_lower,
        tick_upper,
        investor_fee_share_bps,
    });
    
    Ok(())
}
