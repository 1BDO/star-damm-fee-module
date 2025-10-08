use anchor_lang::prelude::*;
use crate::error::FeeModuleError;
use crate::constants::*;

/// Centralized PDA derivation utilities
/// Ensures consistent PDA seeds across all instructions
pub struct PdaUtils;

impl PdaUtils {
    /// Derive owner PDA for fee positions
    pub fn derive_owner_pda(vault: &Pubkey, program_id: &Pubkey) -> (Pubkey, u8) {
        Pubkey::find_program_address(
            &[VAULT_SEED, vault.as_ref(), INVESTOR_FEE_POS_OWNER_SEED],
            program_id
        )
    }

    /// Derive policy account PDA
    pub fn derive_policy_pda(vault: &Pubkey, program_id: &Pubkey) -> (Pubkey, u8) {
        Pubkey::find_program_address(
            &[POLICY_SEED, vault.as_ref()],
            program_id
        )
    }

    /// Derive honorary position PDA
    pub fn derive_honorary_position_pda(
        pool: &Pubkey, 
        position_index: u8,
        program_id: &Pubkey
    ) -> (Pubkey, u8) {
        let index_bytes = position_index.to_le_bytes();
        Pubkey::find_program_address(
            &[HONORARY_POS_SEED, pool.as_ref(), &index_bytes],
            program_id
        )
    }

    /// Derive progress tracking PDA
    pub fn derive_progress_pda(
        vault: &Pubkey,
        day_index: u32,
        program_id: &Pubkey
    ) -> (Pubkey, u8) {
        let day_index_bytes = day_index.to_le_bytes();
        Pubkey::find_program_address(
            &[PROGRESS_SEED, vault.as_ref(), &day_index_bytes],
            program_id
        )
    }

    /// Derive program quote treasury ATA
    /// Note: This is a helper - actual ATA derivation uses associated_token crate
    pub fn derive_treasury_seeds(vault: &Pubkey) -> Vec<u8> {
        let mut seeds = Vec::new();
        seeds.extend_from_slice(VAULT_SEED);
        seeds.extend_from_slice(vault.as_ref());
        seeds.extend_from_slice(QUOTE_TREASURY_SEED);
        seeds
    }

    /// Validate PDA matches expected derivation
    pub fn validate_pda(
        pda: &Pubkey,
        seeds: &[&[u8]],
        program_id: &Pubkey,
        expected_bump: u8,
    ) -> Result<()> {
        let (expected_pda, bump) = Pubkey::find_program_address(seeds, program_id);
        require!(
            pda == &expected_pda && bump == expected_bump,
            FeeModuleError::InvalidPagination
        );
        Ok(())
    }
}
