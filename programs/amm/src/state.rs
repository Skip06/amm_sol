use anchor_lang::prelude::*;

#[account]
#[derive(InitSpace)]
pub struct PoolState {
    pub token_a_mint: Pubkey,
    pub token_b_mint: Pubkey,
    pub lp_mint: Pubkey,
    pub pool_authority_pda: Pubkey,
    pub token_a_vault: Pubkey,
    pub token_b_vault: Pubkey,

    pub pool_state_bump: u8,
    pub lp_mint_bump: u8,
    pub pool_authority_pda_bump: u8,
}
