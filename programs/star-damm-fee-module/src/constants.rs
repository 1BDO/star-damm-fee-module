use anchor_lang::prelude::*;

// Use byte arrays instead of string literals for seeds
pub const VAULT_SEED: &[u8] = b"vault";
pub const INVESTOR_FEE_POS_OWNER_SEED: &[u8] = b"investor_fee_pos_owner";
pub const HONORARY_POS_SEED: &[u8] = b"honorary_pos";
pub const POLICY_SEED: &[u8] = b"policy";
pub const PROGRESS_SEED: &[u8] = b"progress";
pub const QUOTE_TREASURY_SEED: &[u8] = b"quote_treasury";

pub const SECONDS_PER_DAY: i64 = 86400;
pub const BASIS_POINTS_DIVISOR: u64 = 10000;

pub const MAX_INVESTOR_FEE_SHARE_BPS: u16 = 10000;
pub const MIN_TICK_SPACING: i32 = 1;
pub const MAX_POSITION_INDEX: u8 = 255;

pub const DUST_THRESHOLD_LAMPORTS: u64 = 1000;

// Use proper Pubkey types 
pub const DAMM_V2_PROGRAM_ID: Pubkey = Pubkey::new_from_array([1u8; 32]);
pub const STREAMFLOW_PROGRAM_ID: Pubkey = Pubkey::new_from_array([2u8; 32]);