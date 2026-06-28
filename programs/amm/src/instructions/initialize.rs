use anchor_lang::prelude::*;
use crate::constants::*;
use crate::state::PoolState;

#[derive(Accounts)]
pub struct InitializePool<'info> {
    #[account(
        init,
        payer = signer,
        space = 8 + PoolState::INIT_SPACE,
        seeds = [POOL_SEED, token_a_mint.key().as_ref(), token_b_mint.key().as_ref() ],
        bump
    )]
    pub pool_state: Account<'info, PoolState>,

    

    #[account(mut)]
    pub signer: Signer<'info> ,

    pub system_program: Program<'info, System> 
}

pub fn initialize_pool(ctx: Context<InitializePool>) -> Result<()> {
    msg!("Greetings from: {:?}", ctx.program_id);
    ctx.accounts.pool_state.pool_authority_pda = // i need to pda initialize with authority seeds and all 
    Ok(())
}
