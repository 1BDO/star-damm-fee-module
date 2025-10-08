use anchor_lang::prelude::*;
use crate::error::FeeModuleError;

#[account]
pub struct PolicyAccount {
    pub creator: Pubkey,           // 32 bytes
    pub creator_quote_ata: Pubkey, // 32 bytes  
    pub investor_fee_share_bps: u16, // 2 bytes
    pub daily_cap_lamports: Option<u64>, // 1 + 8 = 9 bytes (Anchor uses 9 for Option<u64>)
    pub min_payout_lamports: u64,  // 8 bytes
    pub last_honorary_position: Pubkey, // 32 bytes
    pub bump: u8,                  // 1 byte
    pub paused: bool,              // 1 byte
}                                  // Total: 32+32+2+9+8+32+1+1 = 117 bytes

impl PolicyAccount {
    pub const LEN: usize = 117;  // UPDATE THIS to match actual size
}

#[account]
pub struct ProgressAccount {
    pub last_distribution_ts: i64,    // 8 bytes
    pub day_index: u32,               // 4 bytes  
    pub cumulative_distributed: u64,  // 8 bytes
    pub carry_over: u64,              // 8 bytes
    pub pagination_cursor: Vec<u8>,   // 4 (length) + content
    pub investors_processed: Vec<Pubkey>, // Use Vec instead of array for IDL compatibility
    pub investors_count: u8,          // 1 byte
    pub current_page_hash: [u8; 32],  // 32 bytes
    pub page_number: u16,             // 2 bytes
    pub total_pages: u16,             // 2 bytes
    pub is_last_page: bool,           // 1 byte
    pub bump: u8,                     // 1 byte
}

impl ProgressAccount {
    pub const LEN: usize = 8 + 4 + 8 + 8 + (4 + 32) + (4 + 32 * 50) + 1 + 32 + 2 + 2 + 1 + 1;
    
    pub fn mark_investor_processed(&mut self, pubkey: Pubkey) -> Result<()> {
        if self.investors_processed.len() >= 50 {
            return Err(FeeModuleError::InvalidPagination.into());
        }
        self.investors_processed.push(pubkey);
        self.investors_count = self.investors_processed.len() as u8;
        Ok(())
    }
    
    pub fn is_investor_processed(&self, pubkey: &Pubkey) -> bool {
        self.investors_processed.contains(pubkey)
    }
    
    pub fn hash_investor_streams(streams: &[InvestorStreamInfo]) -> [u8; 32] {
        use anchor_lang::solana_program::hash::hash;
        let mut data = Vec::new();
        for stream in streams {
            data.extend_from_slice(&stream.investor_pubkey.to_bytes());
            data.extend_from_slice(&stream.stream_pubkey.to_bytes());
        }
        hash(&data).to_bytes()
    }
}

#[account]
pub struct HonoraryPositionAccount {
    pub pool: Pubkey,              // 32 bytes
    pub position: Pubkey,          // 32 bytes
    pub owner_pda: Pubkey,         // 32 bytes
    pub quote_mint: Pubkey,        // 32 bytes
    pub base_mint: Pubkey,         // 32 bytes
    pub accrues_quote_only: bool,  // 1 byte
    pub bump: u8,                  // 1 byte
}                                  // Total: 32*5 + 1 + 1 = 162 bytes

impl HonoraryPositionAccount {
    pub const LEN: usize = 162; // UPDATE THIS
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug)]
pub struct InvestorStreamInfo {
    pub investor_pubkey: Pubkey,
    pub stream_pubkey: Pubkey,
    pub investor_quote_ata: Pubkey,
    pub y0_allocation: u64,
}

#[event]
pub struct DistributionEvent {
    pub day_index: u32,
    pub total_claimed: u64,
    pub investor_share: u64,
    pub creator_share: u64,
    pub investor_count: u32,
    pub pagination_page: u16,
    pub is_final_page: bool,
}

#[event]
pub struct PositionInitializedEvent {
    pub pool: Pubkey,
    pub position: Pubkey,
    pub quote_mint: Pubkey,
    pub tick_lower: i32,
    pub tick_upper: i32,
    pub investor_fee_share_bps: u16,
}

#[event]
pub struct PolicyUpdatedEvent {
    pub investor_fee_share_bps: Option<u16>,
    pub daily_cap_lamports: Option<Option<u64>>,
    pub min_payout_lamports: Option<u64>,
}