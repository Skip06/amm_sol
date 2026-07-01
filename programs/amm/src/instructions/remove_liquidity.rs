//will use Burn and burn 
// 1.user's ata -> burn so auth is user's wallet. (user wallet is authority )
// 2.token a : vault_A -> user's token a ata(tokenprog cpi ) (pool pda auht) BUT HOW MUCH 
// 3.token b : vault-b -> user's token b ata (cpi to token prog)(pool pda auht) HOE MUCH
// 
use anchor_lang::prelude::*;
use crate::{error::ErrorCode, state::PoolState};
use crate::constants::*;
use anchor_spl::{token::{ Mint, Token, TokenAccount, TransferChecked, transfer_checked, Burn, burn}};

#[derive(Accounts)]
pub struct RemoveLiquidity<'info>{
    #[account(mut)]
    pub signer: Signer<'info>,

    #[account(
        mut,
        seeds = [POOL_SEED,token_a_mint.key().as_ref(),token_b_mint.key().as_ref()],
        bump = pool_state.pool_state_bump,
    )]
    pub pool_state: Account<'info, PoolState>,  //db to find mint and token acc 

    pub token_a_mint: Account<'info, Mint>, //passes as seeds
    pub token_b_mint: Account<'info, Mint>,

    /// CHECK: This is safe because it is a PDA used as the authority for the vault and LP mint, and is verified by seeds constraints
    #[account(
        seeds = [AUTHORITY_SEED, pool_state.key().as_ref()],
        bump = pool_state.pool_authority_pda_bump,
    )]
    pub pool_authority_pda: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [VAULT_A_SEED, pool_state.key().as_ref()],
        bump,
        token::mint = token_a_mint,
        token::authority = pool_authority_pda,
    )]
    pub token_a_vault: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [VAULT_B_SEED, pool_state.key().as_ref()],
        bump,
        token::mint = token_b_mint,
        token::authority = pool_authority_pda,
    )]
    pub token_b_vault: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [LP_MINT_SEED, pool_state.key().as_ref()],
        bump = pool_state.lp_mint_bump,
        mint::authority = pool_authority_pda,
    )]
    pub lp_mint: Account<'info, Mint>,

    #[account(
        mut,
        token::mint = lp_mint,     // so we know user is not passing jibrish acc
        token::authority = signer, // these are the contrainsts
    )]
    pub user_lp_mint: Account<'info, TokenAccount>,

    #[account(
        mut,
        token::mint = token_a_mint,
        token::authority = signer,
    )]
    pub user_token_a: Account<'info, TokenAccount>,

    #[account(
        mut,
        token::mint = token_b_mint,
        token::authority = signer,
    )]
    pub user_token_b: Account<'info, TokenAccount>,
    
    pub token_program: Program<'info, Token>,
}



pub fn remove_liquidity_handle(ctx: Context<RemoveLiquidity>, lp_coming: u64) -> Result<()>{

    require!(lp_coming > 0,ErrorCode::ZeroAmount);

    //del l /L = del a / A = del b/ B (const pool) need to find del a and del b ohter given
    let lp_supply = ctx.accounts.lp_mint.supply;
    let reserve_a = ctx.accounts.token_a_vault.amount;
    let reserve_b = ctx.accounts.token_b_vault.amount;

    let amount_a = lp_coming.checked_mul(reserve_a).ok_or(ErrorCode::Overflow)?.checked_div(lp_supply).unwrap();
    let amount_b = lp_coming.checked_mul(reserve_b).ok_or(ErrorCode::Overflow)?.checked_div(lp_supply).unwrap();

    let burn_accounts = Burn{
        mint: ctx.accounts.lp_mint.to_account_info(),
        from: ctx.accounts.user_lp_mint.to_account_info(),
        authority: ctx.accounts.signer.to_account_info(),
    };
        
    let cpi_prog = ctx.accounts.token_program.key();
    let cpi_ctx = CpiContext::new(cpi_prog, burn_accounts);
    
    burn(cpi_ctx, lp_coming)?;


    //calculated money should go : vaults -> users ata.
    // for that auth is pool_pda_auth and it will sign by signer's seeds. (token prog cpi)

    let transfer_accounts = TransferChecked { 
        from: ctx.accounts.token_a_vault.to_account_info(),
        mint:  ctx.accounts.token_a_mint.to_account_info(),
        to: ctx.accounts.user_token_a.to_account_info() ,
        authority: ctx.accounts.pool_authority_pda.to_account_info(),
        };
    
    // signerseeds will sign 
    let pool_key = ctx.accounts.pool_state.key();
    let bump = ctx.accounts.pool_state.pool_authority_pda_bump;
    let signer_seeds = &[ // seeds are of type &[u8] and this is a array of seeds => &[&[u8]]
        AUTHORITY_SEED, pool_key.as_ref(),&[bump]
    ];
    
    let cpi_prog = ctx.accounts.token_program.key();
    let cpi_ctx = CpiContext::new(cpi_prog, transfer_accounts);
    let decimals = ctx.accounts.token_a_mint.decimals;
    transfer_checked(cpi_ctx.with_signer(&[signer_seeds]), amount_a, decimals)?;

    // sending back the token b
    let transfer_accounts = TransferChecked { 
        from: ctx.accounts.token_b_vault.to_account_info(),
        mint:  ctx.accounts.token_b_mint.to_account_info(),
        to: ctx.accounts.user_token_b.to_account_info() ,
        authority: ctx.accounts.pool_authority_pda.to_account_info(),
        };
    
    let cpi_prog = ctx.accounts.token_program.key();
    let cpi_ctx = CpiContext::new(cpi_prog, transfer_accounts);
    let decimals = ctx.accounts.token_b_mint.decimals;
    transfer_checked(cpi_ctx.with_signer(&[signer_seeds]), amount_b, decimals)?; // same signer seeds

    Ok(())
}
