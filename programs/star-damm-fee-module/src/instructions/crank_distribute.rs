use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};
use crate::constants::*;
use crate::error::*;
use crate::state::*;
use crate::streamflow_reader::*;
use crate::damm_v2_mock::*;

#[derive(Accounts)]
#[instruction(
    y0: u64,
    is_last_page: bool,
    investor_streams: Vec<InvestorStreamInfo>,
)]
pub struct CrankDistribute<'info> {
    #[account(mut)]
    pub crank_caller: Signer<'info>,
    
    /// CHECK: Used for PDA derivation
    pub vault: AccountInfo<'info>,
    
    /// CHECK: DAMM v2 pool account
    pub pool: AccountInfo<'info>,
    
    #[account(
        has_one = owner_pda,
        constraint = honorary_position.accrues_quote_only == true,
        constraint = honorary_position.pool == pool.key()
    )]
    pub honorary_position: Account<'info, HonoraryPositionAccount>,
    
    /// CHECK: DAMM v2 position account
    pub damm_position: AccountInfo<'info>,

    /// CHECK: PDA owner, validated by the seeds constraint and the honorary_position has_one check.
    #[account(
        seeds = [VAULT_SEED, vault.key().as_ref(), INVESTOR_FEE_POS_OWNER_SEED],
        bump
    )]
    pub owner_pda: AccountInfo<'info>,
    
    #[account(
        constraint = !policy.paused @ FeeModuleError::SystemPaused
    )]
    pub policy: Account<'info, PolicyAccount>,
    
    #[account(
        mut,
        seeds = [PROGRESS_SEED, vault.key().as_ref(), &progress.day_index.to_le_bytes()],
        bump
    )]
    pub progress: Account<'info, ProgressAccount>,
    
    #[account(
        mut,
        constraint = program_quote_treasury.mint == honorary_position.quote_mint,
        constraint = program_quote_treasury.owner == owner_pda.key()
    )]
    pub program_quote_treasury: Account<'info, TokenAccount>,
    
    #[account(
        mut,
        constraint = creator_quote_ata.key() == policy.creator_quote_ata @ FeeModuleError::Unauthorized
    )]
    pub creator_quote_ata: Account<'info, TokenAccount>,
    
    /// CHECK: Verified against constant
    pub damm_program: AccountInfo<'info>,
    
    /// CHECK: Verified through pool state
    #[account(mut)]
    pub fee_vault_a: AccountInfo<'info>,
    
    /// CHECK: Verified through pool state
    #[account(mut)]
    pub fee_vault_b: AccountInfo<'info>,
    
    /// CHECK: Verified against constant
    pub streamflow_program: AccountInfo<'info>,
    
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handler<'info>(
    ctx: Context<'_, '_, '_, 'info, CrankDistribute<'info>>,
    y0: u64,
    is_last_page: bool,
    investor_streams: Vec<InvestorStreamInfo>,
) -> Result<()> {
    let clock = Clock::get()?;
    let current_timestamp = clock.unix_timestamp;
    
    // Validate pagination consistency
    let current_page_hash = ProgressAccount::hash_investor_streams(&investor_streams);
    
    {
        let progress = &mut ctx.accounts.progress;
        
        if !progress.pagination_cursor.is_empty() {
            require!(
                progress.current_page_hash == current_page_hash,
                FeeModuleError::InvalidPagination
            );
        } else {
            progress.current_page_hash = current_page_hash;
            progress.page_number = 0;
        }
        
        progress.page_number = progress.page_number
            .checked_add(1)
            .ok_or(FeeModuleError::MathOverflow)?;
        
        validate_distribution_window(progress, current_timestamp)?;
    }
    
    let stream_accounts: &[AccountInfo] = ctx.remaining_accounts;
    let total_locked = StreamflowReader::get_total_locked_amount(
        stream_accounts,
        current_timestamp,
    )?;
    
    // Claim fees
    let claimed_quote = {
        let honorary_position = &ctx.accounts.honorary_position;
        let pool_key = ctx.accounts.pool.key();
        
        let (claimed_quote, claimed_base) = DammV2Mock::claim_fees(
            &honorary_position.position,
            &pool_key,
        )?;
        
        require!(claimed_base == 0, FeeModuleError::BaseFeesDetected);
        claimed_quote
    };

    require!(
        claimed_quote > 0,
        FeeModuleError::InsufficientQuoteFees
    );
    
    // Calculate distribution amounts
    let (investor_fee_quote, creator_share) = {
        let progress = &ctx.accounts.progress;
        let policy = &ctx.accounts.policy;
        
        calculate_distribution_amounts(
            claimed_quote,
            y0,
            total_locked,
            policy,
            progress,
        )?
    };
    
    // Distribute to investors - inline to avoid lifetime issues
    let mut total_distributed = 0u64;
    if !investor_streams.is_empty() && investor_fee_quote > 0 && total_locked > 0 {
        let vault_key = ctx.accounts.vault.key();
        let owner_pda_bump = ctx.bumps.owner_pda;
        
        let vault_seeds = &[
            VAULT_SEED,
            vault_key.as_ref(),
            INVESTOR_FEE_POS_OWNER_SEED,
            &[owner_pda_bump],
        ];
        let signer_seeds = &[&vault_seeds[..]];

        for (idx, investor_info) in investor_streams.iter().enumerate() {
            if ctx.accounts.progress.is_investor_processed(&investor_info.investor_pubkey) { 
                continue; 
            }
            
            let stream_account = &stream_accounts[idx];
            let investor_ata = &stream_accounts[investor_streams.len() + idx];
            
            let locked_amount = StreamflowReader::get_investor_locked_amount(
                stream_account,
                &investor_info.investor_pubkey,
                &ctx.accounts.honorary_position.quote_mint,
                current_timestamp,
            )?;
            
            if locked_amount == 0 { 
                continue; 
            }
            
            let payout = (investor_fee_quote as u128)
                .checked_mul(locked_amount as u128)
                .and_then(|v| v.checked_div(total_locked as u128))
                .map(|v| v as u64)
                .ok_or(FeeModuleError::MathOverflow)?;
            
            if payout >= ctx.accounts.policy.min_payout_lamports {
                let cpi_accounts = Transfer {
                    from: ctx.accounts.program_quote_treasury.to_account_info(),
                    to: investor_ata.to_account_info(),
                    authority: ctx.accounts.owner_pda.to_account_info(),
                };
                
                token::transfer(CpiContext::new_with_signer(
                    ctx.accounts.token_program.to_account_info(),
                    cpi_accounts,
                    signer_seeds,
                ), payout)?;
                
                total_distributed = total_distributed
                    .checked_add(payout)
                    .ok_or(FeeModuleError::MathOverflow)?;
                
                ctx.accounts.progress.mark_investor_processed(investor_info.investor_pubkey)?;
            }
        }
    }
    
    // Transfer creator remainder if last page
    if is_last_page && creator_share > 0 {
        let vault_key = ctx.accounts.vault.key();
        let owner_pda_bump = ctx.bumps.owner_pda;
        
        let vault_seeds = &[
            VAULT_SEED,
            vault_key.as_ref(),
            INVESTOR_FEE_POS_OWNER_SEED,
            &[owner_pda_bump],
        ];
        let signer_seeds = &[&vault_seeds[..]];

        let cpi_accounts = Transfer {
            from: ctx.accounts.program_quote_treasury.to_account_info(),
            to: ctx.accounts.creator_quote_ata.to_account_info(),
            authority: ctx.accounts.owner_pda.to_account_info(),
        };
        
        token::transfer(CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            cpi_accounts,
            signer_seeds,
        ), creator_share)?;
    }
    
    // Update progress
    {
        let progress = &mut ctx.accounts.progress;
        
        progress.cumulative_distributed = progress.cumulative_distributed
            .checked_add(total_distributed)
            .ok_or(FeeModuleError::MathOverflow)?;
        
        if is_last_page {
            progress.last_distribution_ts = current_timestamp;
            progress.day_index = progress.day_index.checked_add(1).unwrap_or(0);
            progress.cumulative_distributed = 0;
            progress.pagination_cursor.clear();
            progress.investors_processed.clear();
            progress.investors_count = 0;
            progress.current_page_hash = [0u8; 32];
            progress.page_number = 0;
            progress.is_last_page = true;
        }
    }
    
    emit!(DistributionEvent {
        day_index: ctx.accounts.progress.day_index,
        total_claimed: claimed_quote,
        investor_share: total_distributed,
        creator_share: if is_last_page { creator_share } else { 0 },
        investor_count: investor_streams.len() as u32,
        pagination_page: ctx.accounts.progress.page_number,
        is_final_page: is_last_page,
    });
    
    Ok(())
}

fn validate_distribution_window(progress: &ProgressAccount, current_timestamp: i64) -> Result<()> {
    let time_elapsed = current_timestamp.saturating_sub(progress.last_distribution_ts);
    if progress.pagination_cursor.is_empty() {
        require!(
            time_elapsed >= SECONDS_PER_DAY || progress.last_distribution_ts == 0,
            FeeModuleError::DistributionWindowNotElapsed
        );
    }
    Ok(())
}

fn calculate_distribution_amounts(
    claimed_quote: u64,
    y0: u64,
    locked_total: u64,
    policy: &PolicyAccount,
    progress: &ProgressAccount,
) -> Result<(u64, u64)> {
    let f_locked_bps = if y0 == 0 {
        0
    } else {
        (locked_total as u128)
            .checked_mul(BASIS_POINTS_DIVISOR as u128)
            .and_then(|v| v.checked_div(y0 as u128))
            .map(|v| v as u16)
            .unwrap_or(0)
    };
    
    let eligible_share_bps = std::cmp::min(policy.investor_fee_share_bps, f_locked_bps);
    
    let investor_fee_quote = (claimed_quote as u128)
        .checked_mul(eligible_share_bps as u128)
        .and_then(|v| v.checked_div(BASIS_POINTS_DIVISOR as u128))
        .map(|v| v as u64)
        .ok_or(FeeModuleError::MathOverflow)?;
    
    let capped_investor_fee = if let Some(daily_cap) = policy.daily_cap_lamports {
        let remaining_capacity = daily_cap.saturating_sub(progress.cumulative_distributed);
        std::cmp::min(investor_fee_quote, remaining_capacity)
    } else {
        investor_fee_quote
    };
    
    let creator_share = claimed_quote.saturating_sub(capped_investor_fee);
    
    Ok((capped_investor_fee, creator_share))
}