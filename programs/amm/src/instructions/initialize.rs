use anchor_lang::prelude::*;
use anchor_spl::token::{Token,Mint, TokenAccount};
use crate::constants::*;
use crate::error::ErrorCode;
use crate::state::PoolState;

#[derive(Accounts)]
pub struct InitializePool<'info> {
    #[account(         //by default it assumes our program is its owner
        init,
        payer = signer,
        space = 8 + PoolState::INIT_SPACE,
        seeds = [POOL_SEED, token_a_mint.key().as_ref(), token_b_mint.key().as_ref() ],
        bump
    )]
    pub pool_state: Account<'info, PoolState>,  // deserializes to PoolState
    
    // pool authority pda can exist with out a acc (without init(that means no payer)) as its a pda does not store anything . 
    // it just signs for the cpi of token vaults and is authority of 2 vaults so 
    /// CHECK: This is safe because it is a PDA used as the authority for the vault and LP mint, and is verified by seeds constraints
    #[account(
        seeds = [AUTHORITY_SEED, pool_state.key().as_ref()],
        bump
    )]
    pub pool_authority_pda: UncheckedAccount<'info>, // not Account o/w all the checks would happen

    pub token_a_mint: Account<'info, Mint>,
    pub token_b_mint: Account<'info, Mint>,

    #[account(
            init,
            payer = signer,
            seeds = [LP_MINT_SEED, pool_state.key().as_ref()],
            bump,
            mint::decimals = 9,
            mint::authority = pool_authority_pda,
        )]
        pub lp_mint: Account<'info, Mint>,
    
        #[account(
            init,
            payer = signer,
            seeds = [VAULT_A_SEED, pool_state.key().as_ref()],
            bump,
            token::mint = token_a_mint,
            token::authority = pool_authority_pda,
        )]
        pub token_a_vault: Account<'info, TokenAccount>,
    
        #[account(
            init,
            payer = signer,
            seeds = [VAULT_B_SEED, pool_state.key().as_ref()],
            bump,
            token::mint = token_b_mint,
            token::authority = pool_authority_pda,
        )]
        pub token_b_vault: Account<'info, TokenAccount>,


    #[account(mut)]
    pub signer: Signer<'info>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,

    /// CHECK: Reverse seeds fix the address. Only ownership is needed to detect a legacy pool.
    #[account(
        seeds = [POOL_SEED, token_b_mint.key().as_ref(), token_a_mint.key().as_ref()],
        bump,
    )]
    pub reverse_pool_state: UncheckedAccount<'info>,
}

pub fn initialize_pool(ctx: Context<InitializePool>) -> Result<()> {
    let mint_a = ctx.accounts.token_a_mint.key();
    let mint_b = ctx.accounts.token_b_mint.key();
    require!(mint_a != mint_b, ErrorCode::IdenticalPoolMints);
    require!(mint_a.to_bytes() < mint_b.to_bytes(), ErrorCode::NonCanonicalMintOrder);
    require_keys_neq!(*ctx.accounts.reverse_pool_state.owner, *ctx.program_id, ErrorCode::LegacyPoolExists);
    let pool_state = &mut ctx.accounts.pool_state;
        pool_state.token_a_mint = ctx.accounts.token_a_mint.key();
        pool_state.token_b_mint = ctx.accounts.token_b_mint.key();
        pool_state.lp_mint = ctx.accounts.lp_mint.key();
        pool_state.pool_authority_pda = ctx.accounts.pool_authority_pda.key();
        pool_state.token_a_vault = ctx.accounts.token_a_vault.key();
        pool_state.token_b_vault = ctx.accounts.token_b_vault.key();
    
        pool_state.pool_state_bump = ctx.bumps.pool_state;
        pool_state.lp_mint_bump = ctx.bumps.lp_mint;
        pool_state.pool_authority_pda_bump = ctx.bumps.pool_authority_pda;
        Ok(())
}
