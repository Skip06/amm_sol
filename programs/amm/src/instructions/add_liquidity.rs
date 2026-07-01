
//the money will move from user owned ata acc to the vaults. amm prog will do cpi to token prog for that. 
// then program calculatess how much lp to mint this user => mint lp => send it to user's lp ata.
// accounts and programs this ix will touch => user's 3 ata, 
// token prog(cpi (owner)), user's wallet depositing, poolstate, pool auth pda (sign lp mint auth) , vault a , vault b , lp mint, 
// mint accounts for transfer_checked() => verifies decimals then proceed also they are seeds 
use anchor_lang::prelude::*;
use crate::error::ErrorCode;
use crate::state::PoolState;
use crate::constants::*;
use anchor_spl::{token::{mint_to, Mint, MintTo, Token, TokenAccount, TransferChecked, transfer_checked}};

//3 user's ata accounts will be passed by users ofc amm prog wont intialize 
#[derive(Accounts)]
pub struct AddLiquidity<'info>{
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
        bump,  //not in struct so will recompute. 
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

pub fn add_liquidity_handle(ctx: Context<AddLiquidity>, amount_a:u64, amount_b: u64, min_lp_out: u64) -> Result<()>{
    //send token from wallet's ata to vault (cpi to token prog)
    // using transfer_checked and TransferChecked

    let transfer_ix = TransferChecked{
        from: ctx.accounts.user_token_a.to_account_info(),
        mint: ctx.accounts.token_a_mint.to_account_info(),
        to: ctx.accounts.token_a_vault.to_account_info(),
        authority: ctx.accounts.signer.to_account_info(),
    };

    let cpi_program = ctx.accounts.token_program.key();
    let cpi_ctx = CpiContext::new(cpi_program, transfer_ix);
    let decimals = ctx.accounts.token_a_mint.decimals;
    transfer_checked(cpi_ctx, amount_a, decimals)?;

    let transfer_ix = TransferChecked{
        from: ctx.accounts.user_token_b.to_account_info(),
        mint: ctx.accounts.token_b_mint.to_account_info(),
        to: ctx.accounts.token_b_vault.to_account_info(),
        authority: ctx.accounts.signer.to_account_info(),
    };

    let cpi_program = ctx.accounts.token_program.key();
    let cpi_ctx = CpiContext::new(cpi_program, transfer_ix);
    let decimals = ctx.accounts.token_b_mint.decimals;
    transfer_checked(cpi_ctx, amount_b, decimals)?;


    // need to calc lp tokens to mint.
    let lp_supply = ctx.accounts.lp_mint.supply;
    let reserve_a = ctx.accounts.token_a_vault.amount;
    let reserve_b = ctx.accounts.token_b_vault.amount;

    let lp_to_mint = crate::math::calculate_lp_tokens_to_mint(
        amount_a, amount_b, reserve_a, reserve_b, lp_supply
    )?;
    // Slippage protection check
    require!(lp_to_mint >= min_lp_out, ErrorCode::SlippageExceeded);

    // now we mint using MintTo and mint_to
    let mint_accounts = MintTo{
        mint: ctx.accounts.lp_mint.to_account_info(),
        to: ctx.accounts.user_lp_mint.to_account_info(),
        authority: ctx.accounts.pool_authority_pda.to_account_info(),
    };
    // signerseeds will sign 
    let pool_key = ctx.accounts.pool_state.key();
    let bump = ctx.accounts.pool_state.pool_authority_pda_bump;
    let signer_seeds = &[ // seeds are of type &[u8] and this is a array of seeds => &[&[u8]]
        AUTHORITY_SEED, pool_key.as_ref(),&[bump]
    ];

    let cpi_program = ctx.accounts.token_program.key();
    let cpi_ctx = CpiContext::new(cpi_program, mint_accounts);
        // .with_signer(&[signer_seeds]); if u do like this the temply created arr gets destroyed before mint_to can use it 

    mint_to(cpi_ctx.with_signer(&[signer_seeds]), lp_to_mint)?;
    
    Ok(())
}






//ata prog(to create the users ata acc(cpi to system pro and tokentprog(init the acc) => tokenprog is owner and user;swallet is auth)), 