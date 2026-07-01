use anchor_lang::prelude::*;
use crate::state::PoolState;
use crate::constants::*;
use anchor_spl::{token::{ Mint, Token, TokenAccount, TransferChecked, transfer_checked, Burn, burn}};
use crate::error::ErrorCode;

#[derive(Accounts)]
pub struct Swap<'info>{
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
//fees= > 0.3 % 
// say reserves was 100 and 100 user sent 10sol => eff i/p after fees => 9.97. 
// (100+9.97) y = 10000 but user receives (100 - y) => simplify => (100 * 9.97)/100+9.97 : num 100 is res_out den 100 is res_in


pub fn swap_handle(ctx: Context<Swap>, amount_in: u64, min_out: u64, is_a_to_b: bool) -> Result<()>{

    require!(amount_in > 0,ErrorCode::ZeroAmount);
    
    //calulated the amount out 
    let reserve_a = ctx.accounts.token_a_vault.amount;
    let reserve_b = ctx.accounts.token_b_vault.amount;
    
    let (reserve_in, reserve_out) = if is_a_to_b {
        (reserve_a, reserve_b)
    } else {
        (reserve_b, reserve_a)
    };

    let amount_out = crate::math::calculate_swap_amount_out(
        amount_in, reserve_in, reserve_out
    )?;

    require!(amount_out >= min_out,ErrorCode::SlippageExceeded); //slippage protection

    if is_a_to_b {
        // user sent token a to vault a and expecting token b in his tokenb acc
        let transfer_ix = TransferChecked{
            from: ctx.accounts.user_token_a.to_account_info(),
            mint: ctx.accounts.token_a_mint.to_account_info(),
            to: ctx.accounts.token_a_vault.to_account_info(),
            authority: ctx.accounts.signer.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.key();
        let cpi_ctx = CpiContext::new(cpi_program, transfer_ix);
        let decimals = ctx.accounts.token_a_mint.decimals;
        transfer_checked(cpi_ctx, amount_in, decimals)?;

        //sent the amount from vault to user's ata. 
        let transfer_accounts = TransferChecked { 
            from: ctx.accounts.token_b_vault.to_account_info(),
            mint:  ctx.accounts.token_b_mint.to_account_info(),
            to: ctx.accounts.user_token_b.to_account_info() ,
            authority: ctx.accounts.pool_authority_pda.to_account_info(),
            };
        let pool_key = ctx.accounts.pool_state.key();
        let bump = ctx.accounts.pool_state.pool_authority_pda_bump;
        let signer_seeds = &[ // seeds are of type &[u8] and this is a array of seeds => &[&[u8]]
            AUTHORITY_SEED, pool_key.as_ref(),&[bump]
        ];
        let cpi_prog = ctx.accounts.token_program.key();
        let cpi_ctx = CpiContext::new(cpi_prog, transfer_accounts);
        let decimals = ctx.accounts.token_b_mint.decimals;
        transfer_checked(cpi_ctx.with_signer(&[signer_seeds]), amount_out, decimals)?; 
    } else {
        // user sent token b to vault b and expecting token a in his token a acc
        let transfer_ix = TransferChecked{
            from: ctx.accounts.user_token_b.to_account_info(),
            mint: ctx.accounts.token_b_mint.to_account_info(),
            to: ctx.accounts.token_b_vault.to_account_info(),
            authority: ctx.accounts.signer.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.key();
        let cpi_ctx = CpiContext::new(cpi_program, transfer_ix);
        let decimals = ctx.accounts.token_b_mint.decimals;
        transfer_checked(cpi_ctx, amount_in, decimals)?;

        //sent the amount from vault to user's ata. 
        let transfer_accounts = TransferChecked { 
            from: ctx.accounts.token_a_vault.to_account_info(),
            mint:  ctx.accounts.token_a_mint.to_account_info(),
            to: ctx.accounts.user_token_a.to_account_info() ,
            authority: ctx.accounts.pool_authority_pda.to_account_info(),
            };
        let pool_key = ctx.accounts.pool_state.key();
        let bump = ctx.accounts.pool_state.pool_authority_pda_bump;
        let signer_seeds = &[ // seeds are of type &[u8] and this is a array of seeds => &[&[u8]]
            AUTHORITY_SEED, pool_key.as_ref(),&[bump]
        ];
        let cpi_prog = ctx.accounts.token_program.key();
        let cpi_ctx = CpiContext::new(cpi_prog, transfer_accounts);
        let decimals = ctx.accounts.token_a_mint.decimals;
        transfer_checked(cpi_ctx.with_signer(&[signer_seeds]), amount_out, decimals)?; 
    }

    Ok(())
}