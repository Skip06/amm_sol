pub mod constants;
pub mod error;
pub mod instructions;
pub mod state;

use anchor_lang::prelude::*;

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
}
