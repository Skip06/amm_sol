pub mod constants;
pub mod error;
pub mod instructions;
pub mod math;
pub mod state;

use anchor_lang::prelude::*;

pub use math::*;

pub use constants::*;
pub use instructions::*;
pub use state::*;

declare_id!("EMAiaRobF5d2Q6uqj3i5gk3SfKrWzb8EKBePVrBuLWn3");

#[program]
pub mod amm {
    use super::*;

    pub fn initialize(ctx: Context<InitializePool>) -> Result<()> {
        initialize_pool(ctx)
    }

    pub fn add_liquidity(
        ctx: Context<AddLiquidity>,
        amount_a: u64,
        amount_b: u64,
        min_lp_out: u64,
    ) -> Result<()> {
        add_liquidity_handle(ctx, amount_a, amount_b, min_lp_out)
    }

    pub fn remove_liquidity(
        ctx: Context<RemoveLiquidity>,
        lp_amount: u64,
        min_a_out: u64,
        min_b_out: u64,
    ) -> Result<()> {
        remove_liquidity_handle(ctx, lp_amount, min_a_out, min_b_out)
    }

    pub fn swap(ctx: Context<Swap>, amount_in: u64, min_out: u64, is_a_to_b: bool) -> Result<()> {
        swap_handle(ctx, amount_in, min_out, is_a_to_b)
    }
}
