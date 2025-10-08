use anchor_lang::prelude::*;

use instructions::*;
pub use state::InvestorStreamInfo;


// Module declarations
mod constants;
mod error;
mod state;
mod instructions;
mod utils;
mod damm_v2_mock;
mod streamflow_reader;
mod pda_utils;


declare_id!("CcWeC6LXdbjsgpWmNYrABYfJB3KzPkRvgxUKiTh3HyJy");

#[program]
pub mod star_damm_fee_module {
    use super::*;

    pub fn initialize_honorary_position(
        // NOW we use the simple name, which the macro can find.
        ctx: Context<InitializeHonoraryPosition>,
        investor_fee_share_bps: u16,
        daily_cap_lamports: Option<u64>,
        min_payout_lamports: u64,
        tick_lower: i32,
        tick_upper: i32,
        position_index: u8,
    ) -> Result<()> {
        // The handler call can be simplified too.
        initialize_honorary_position::handler(
            ctx,
            investor_fee_share_bps,
            daily_cap_lamports,
            min_payout_lamports,
            tick_lower,
            tick_upper,
            position_index,
        )
    }

    pub fn crank_distribute<'info>(
        // Use the simple name here as well.
        ctx: Context<'_, '_, '_, 'info, CrankDistribute<'info>>,
        y0: u64,
        is_last_page: bool,
        investor_streams: Vec<InvestorStreamInfo>,
    ) -> Result<()> {
        crank_distribute::handler(ctx, y0, is_last_page, investor_streams)
    }

    pub fn update_policy(
        ctx: Context<UpdatePolicy>,
        investor_fee_share_bps: Option<u16>,
        daily_cap_lamports: Option<Option<u64>>,
        min_payout_lamports: Option<u64>,
    ) -> Result<()> {
        update_policy::handler(
            ctx,
            investor_fee_share_bps,
            daily_cap_lamports,
            min_payout_lamports,
        )
    }

    pub fn set_pause_state(
        ctx: Context<SetPauseState>,
        paused: bool,
    ) -> Result<()> {
        set_pause_state::handler(ctx, paused)
    }
}