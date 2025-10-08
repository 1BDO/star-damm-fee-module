use anchor_lang::prelude::*;
use crate::error::*;

pub const STREAM_STRUCT_SIZE: usize = 320;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug)]
pub struct StreamflowStream {
    pub magic: u64,
    pub created_at: i64,
    pub withdrawn_amount: u64,
    pub deposited_amount: u64,
    pub canceled_at: i64,
    pub cliff: u64,
    pub end_time: i64,
    pub start_time: i64,
    pub recipient: Pubkey,
    pub mint: Pubkey,
}

impl StreamflowStream {
    pub fn calculate_vested_amount(&self, current_timestamp: i64) -> Result<u64> {
        if current_timestamp < self.start_time {
            return Ok(0);
        }
        
        if current_timestamp >= self.end_time {
            return Ok(self.deposited_amount);
        }
        
        let total_duration = self.end_time.saturating_sub(self.start_time) as u64;
        let elapsed = (current_timestamp - self.start_time) as u64;
        
        if total_duration == 0 {
            return Ok(0);
        }
        
        let vested = (self.deposited_amount as u128)
            .checked_mul(elapsed as u128)
            .and_then(|v| v.checked_div(total_duration as u128))
            .map(|v| v as u64)
            .ok_or(FeeModuleError::MathOverflow)?;
        
        Ok(vested)
    }
    
    pub fn calculate_locked_amount(&self, current_timestamp: i64) -> Result<u64> {
        let vested = self.calculate_vested_amount(current_timestamp)?;
        let available = self.deposited_amount.saturating_sub(self.withdrawn_amount);
        let locked = available.saturating_sub(vested);
        Ok(locked)
    }
    
    pub fn is_active(&self, current_timestamp: i64) -> bool {
        self.canceled_at == 0 && 
        current_timestamp >= self.start_time && 
        current_timestamp <= self.end_time
    }
}

pub struct StreamflowReader;

impl StreamflowReader {
    pub fn read_stream(account_info: &AccountInfo) -> Result<StreamflowStream> {
        let data = account_info.try_borrow_data()?;
        
        if data.len() < 100 {
            return Err(FeeModuleError::InvalidStreamflowData.into());
        }
        
        let mut slice = &data[8..];
        StreamflowStream::deserialize(&mut slice)
            .map_err(|_| FeeModuleError::InvalidStreamflowData.into())
    }
    
    pub fn get_total_locked_amount(
        stream_accounts: &[AccountInfo],
        current_timestamp: i64,
    ) -> Result<u64> {
        let mut total_locked = 0u64;
        
        for account_info in stream_accounts {
            let stream = Self::read_stream(account_info)?;
            
            if stream.is_active(current_timestamp) {
                let locked = stream.calculate_locked_amount(current_timestamp)?;
                total_locked = total_locked.checked_add(locked)
                    .ok_or(FeeModuleError::MathOverflow)?;
            }
        }
        
        Ok(total_locked)
    }
    
    pub fn get_investor_locked_amount(
        stream_account: &AccountInfo,
        expected_investor: &Pubkey,
        expected_mint: &Pubkey,
        current_timestamp: i64,
    ) -> Result<u64> {
        let stream = Self::read_stream(stream_account)?;
        
        require_eq!(stream.recipient, *expected_investor, FeeModuleError::InvalidStreamflowData);
        require_eq!(stream.mint, *expected_mint, FeeModuleError::InvalidStreamflowData);
        
        if !stream.is_active(current_timestamp) {
            return Ok(0);
        }
        
        stream.calculate_locked_amount(current_timestamp)
    }
}