use {
    anchor_lang::{
        prelude::Pubkey, solana_program::instruction::Instruction, InstructionData, ToAccountMetas,
    },
    litesvm::LiteSVM,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

const SPL_TOKEN: Pubkey = solana_pubkey::pubkey!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
const SYSVAR_RENT: Pubkey = solana_pubkey::pubkey!("SysvarRent111111111111111111111111111111111");

// spl-token v8 uses solana-instruction v2.x, but litesvm needs v3.x — types conflict.
// So we build all SPL token instructions manually.
fn init_mint_ix(mint: Pubkey, authority: Pubkey) -> Instruction {
    let mut data = vec![0u8, 9]; // ix=0 (InitializeMint), decimals=9
    data.extend_from_slice(authority.as_ref());
    data.push(0u8);
    Instruction::new_with_bytes(
        SPL_TOKEN,
        &data,
        vec![
            anchor_lang::solana_program::instruction::AccountMeta::new(mint, false),
            anchor_lang::solana_program::instruction::AccountMeta::new_readonly(SYSVAR_RENT, false),
        ],
    )
}

// ix=18 (InitializeAccount3): no rent sysvar needed
fn init_token_account_ix(account: Pubkey, mint: Pubkey, owner: Pubkey) -> Instruction {
    let mut data = vec![18u8];
    data.extend_from_slice(owner.as_ref());
    Instruction::new_with_bytes(
        SPL_TOKEN,
        &data,
        vec![
            anchor_lang::solana_program::instruction::AccountMeta::new(account, false),
            anchor_lang::solana_program::instruction::AccountMeta::new_readonly(mint, false),
        ],
    )
}

// ix=7 (MintTo)
fn mint_to_ix(mint: Pubkey, to: Pubkey, authority: Pubkey, amount: u64) -> Instruction {
    let mut data = vec![7u8];
    data.extend_from_slice(&amount.to_le_bytes());
    Instruction::new_with_bytes(
        SPL_TOKEN,
        &data,
        vec![
            anchor_lang::solana_program::instruction::AccountMeta::new(mint, false),
            anchor_lang::solana_program::instruction::AccountMeta::new(to, false),
            anchor_lang::solana_program::instruction::AccountMeta::new_readonly(authority, true),
        ],
    )
}

/// Boots LiteSVM, loads the program, creates two token mints, funds the payer.
fn setup() -> (LiteSVM, Keypair, Pubkey, Pubkey) {
    let payer = Keypair::new();
    let mint_a = Keypair::new();
    let mint_b = Keypair::new();
    let mut svm = LiteSVM::new();

    svm.add_program(amm::id(), include_bytes!("../../../target/deploy/amm.so"))
        .unwrap();
    svm.airdrop(&payer.pubkey(), 10_000_000_000).unwrap();

    let mint_rent = svm.minimum_balance_for_rent_exemption(82);
    let ixs = [
        anchor_lang::solana_program::system_instruction::create_account(
            &payer.pubkey(),
            &mint_a.pubkey(),
            mint_rent,
            82,
            &SPL_TOKEN,
        ),
        init_mint_ix(mint_a.pubkey(), payer.pubkey()),
        anchor_lang::solana_program::system_instruction::create_account(
            &payer.pubkey(),
            &mint_b.pubkey(),
            mint_rent,
            82,
            &SPL_TOKEN,
        ),
        init_mint_ix(mint_b.pubkey(), payer.pubkey()),
    ];
    let bh = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&ixs, Some(&payer.pubkey()), &bh);
    let tx =
        VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&payer, &mint_a, &mint_b])
            .unwrap();
    svm.send_transaction(tx).expect("mint creation failed");

    let mut mints = [mint_a.pubkey(), mint_b.pubkey()];
    mints.sort_unstable_by_key(|mint| mint.to_bytes());
    (svm, payer, mints[0], mints[1])
}

/// Signs and sends a single instruction, then expires the blockhash.
fn send(svm: &mut LiteSVM, payer: &Keypair, ix: Instruction) -> Result<(), String> {
    let blockhash = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[ix], Some(&payer.pubkey()), &blockhash);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[payer]).unwrap();
    let res = svm
        .send_transaction(tx)
        .map(|_| ())
        .map_err(|e| e.meta.logs.join("\n"));
    svm.expire_blockhash();
    res
}

fn initialize_ix(payer: &Keypair, mint_a: Pubkey, mint_b: Pubkey) -> Instruction {
    let program_id = amm::id();
    let (pool_state, _) =
        Pubkey::find_program_address(&[b"pool", mint_a.as_ref(), mint_b.as_ref()], &program_id);
    let (pool_auth, _) =
        Pubkey::find_program_address(&[b"authority", pool_state.as_ref()], &program_id);
    let (lp_mint, _) =
        Pubkey::find_program_address(&[b"lp_mint", pool_state.as_ref()], &program_id);
    let (vault_a, _) =
        Pubkey::find_program_address(&[b"vault_a", pool_state.as_ref()], &program_id);
    let (vault_b, _) =
        Pubkey::find_program_address(&[b"vault_b", pool_state.as_ref()], &program_id);

    let (reverse_pool_state, _) =
        Pubkey::find_program_address(&[b"pool", mint_b.as_ref(), mint_a.as_ref()], &program_id);

    Instruction::new_with_bytes(
        program_id,
        &amm::instruction::Initialize {}.data(),
        amm::accounts::InitializePool {
            pool_state,
            pool_authority_pda: pool_auth,
            token_a_mint: mint_a,
            token_b_mint: mint_b,
            lp_mint,
            token_a_vault: vault_a,
            token_b_vault: vault_b,
            signer: payer.pubkey(),
            token_program: anchor_spl::token::ID,
            system_program: anchor_lang::solana_program::system_program::ID,
            reverse_pool_state,
        }
        .to_account_metas(None),
    )
}

fn add_liquidity_ix(
    payer: &Keypair,
    mint_a: Pubkey,
    mint_b: Pubkey,
    user_token_a: Pubkey,
    user_token_b: Pubkey,
    user_lp: Pubkey,
    amount_a: u64,
    amount_b: u64,
) -> Instruction {
    let program_id = amm::id();
    let (pool_state, _) =
        Pubkey::find_program_address(&[b"pool", mint_a.as_ref(), mint_b.as_ref()], &program_id);
    let (pool_auth, _) =
        Pubkey::find_program_address(&[b"authority", pool_state.as_ref()], &program_id);
    let (lp_mint, _) =
        Pubkey::find_program_address(&[b"lp_mint", pool_state.as_ref()], &program_id);
    let (vault_a, _) =
        Pubkey::find_program_address(&[b"vault_a", pool_state.as_ref()], &program_id);
    let (vault_b, _) =
        Pubkey::find_program_address(&[b"vault_b", pool_state.as_ref()], &program_id);

    Instruction::new_with_bytes(
        program_id,
        &amm::instruction::AddLiquidity {
            amount_a,
            amount_b,
            min_lp_out: 1,
        }
        .data(),
        amm::accounts::AddLiquidity {
            signer: payer.pubkey(),
            pool_state,
            token_a_mint: mint_a,
            token_b_mint: mint_b,
            pool_authority_pda: pool_auth,
            token_a_vault: vault_a,
            token_b_vault: vault_b,
            lp_mint,
            user_lp_mint: user_lp,
            user_token_a,
            user_token_b,
            token_program: anchor_spl::token::ID,
        }
        .to_account_metas(None),
    )
}

/// Creates a new token account for `owner` holding `mint` tokens and returns its pubkey.
fn create_token_account(svm: &mut LiteSVM, payer: &Keypair, mint: Pubkey, owner: Pubkey) -> Pubkey {
    let account = Keypair::new();
    let rent = svm.minimum_balance_for_rent_exemption(165);
    let ixs = [
        anchor_lang::solana_program::system_instruction::create_account(
            &payer.pubkey(),
            &account.pubkey(),
            rent,
            165,
            &SPL_TOKEN,
        ),
        init_token_account_ix(account.pubkey(), mint, owner),
    ];
    let bh = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&ixs, Some(&payer.pubkey()), &bh);
    let tx =
        VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[payer, &account]).unwrap();
    svm.send_transaction(tx)
        .expect("create_token_account failed");
    account.pubkey()
}

/// Mints `amount` tokens to `to` via the payer (who is mint authority).
fn mint_tokens(svm: &mut LiteSVM, payer: &Keypair, mint: Pubkey, to: Pubkey, amount: u64) {
    let ix = mint_to_ix(mint, to, payer.pubkey(), amount);
    let bh = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[ix], Some(&payer.pubkey()), &bh);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[payer]).unwrap();
    svm.send_transaction(tx).expect("mint_tokens failed");
}

/// Reads the raw `amount` field from a token account (offset 64, 8 bytes LE).
fn read_token_balance(svm: &LiteSVM, account: &Pubkey) -> u64 {
    let data = svm
        .get_account(account)
        .expect("token account not found")
        .data;
    u64::from_le_bytes(data[64..72].try_into().unwrap())
}

/// Reads the raw `supply` field from a mint account (offset 36, 8 bytes LE).
fn read_mint_supply(svm: &LiteSVM, mint: &Pubkey) -> u64 {
    let data = svm.get_account(mint).expect("mint not found").data;
    u64::from_le_bytes(data[36..44].try_into().unwrap())
}

// ── Tests ──────────────────────────────────────────────────────────────────────

#[test]
fn test_liquidity_round_trip_and_swaps_without_lp_account() {
    let (mut svm, payer, mint_a, mint_b) = setup();

    // initialize pool
    send(&mut svm, &payer, initialize_ix(&payer, mint_a, mint_b)).unwrap();

    // derive pool PDAs
    let (pool_state, _) =
        Pubkey::find_program_address(&[b"pool", mint_a.as_ref(), mint_b.as_ref()], &amm::id());
    let (vault_a, _) = Pubkey::find_program_address(&[b"vault_a", pool_state.as_ref()], &amm::id());
    let (vault_b, _) = Pubkey::find_program_address(&[b"vault_b", pool_state.as_ref()], &amm::id());
    let (lp_mint, _) = Pubkey::find_program_address(&[b"lp_mint", pool_state.as_ref()], &amm::id());

    // create user token accounts
    let user_token_a = create_token_account(&mut svm, &payer, mint_a, payer.pubkey());
    let user_token_b = create_token_account(&mut svm, &payer, mint_b, payer.pubkey());
    let user_lp = create_token_account(&mut svm, &payer, lp_mint, payer.pubkey());

    // fund user token accounts
    mint_tokens(&mut svm, &payer, mint_a, user_token_a, 100);
    mint_tokens(&mut svm, &payer, mint_b, user_token_b, 100);

    // execute add_liquidity
    send(
        &mut svm,
        &payer,
        add_liquidity_ix(
            &payer,
            mint_a,
            mint_b,
            user_token_a,
            user_token_b,
            user_lp,
            100,
            100,
        ),
    )
    .unwrap();

    // verify vault balances
    assert_eq!(read_token_balance(&svm, &vault_a), 100);
    assert_eq!(read_token_balance(&svm, &vault_b), 100);

    // verify user received LP tokens
    let lp_balance = read_token_balance(&svm, &user_lp);
    assert_eq!(lp_balance, 100);

    // verify LP supply equals minted amount
    assert_eq!(read_mint_supply(&svm, &lp_mint), lp_balance);

    assert_eq!(read_token_balance(&svm, &user_token_a), 0);
    assert_eq!(read_token_balance(&svm, &user_token_b), 0);

    let second_provider = Keypair::new();
    svm.airdrop(&second_provider.pubkey(), 1_000_000_000)
        .unwrap();
    let second_a = create_token_account(&mut svm, &payer, mint_a, second_provider.pubkey());
    let second_b = create_token_account(&mut svm, &payer, mint_b, second_provider.pubkey());
    let second_lp = create_token_account(&mut svm, &payer, lp_mint, second_provider.pubkey());
    mint_tokens(&mut svm, &payer, mint_a, second_a, 50);
    mint_tokens(&mut svm, &payer, mint_b, second_b, 80);
    let deposit = add_liquidity_ix(
        &second_provider,
        mint_a,
        mint_b,
        second_a,
        second_b,
        second_lp,
        50,
        80,
    );
    send(&mut svm, &second_provider, deposit).unwrap();
    assert_eq!(read_token_balance(&svm, &second_a), 0);
    assert_eq!(read_token_balance(&svm, &second_b), 30);
    assert_eq!(read_token_balance(&svm, &second_lp), 50);
    assert_eq!(read_token_balance(&svm, &user_lp), 100);
    assert_eq!(read_token_balance(&svm, &vault_a), 150);
    assert_eq!(read_token_balance(&svm, &vault_b), 150);
    assert_eq!(read_mint_supply(&svm, &lp_mint), 150);

    let trader = Keypair::new();
    svm.airdrop(&trader.pubkey(), 1_000_000_000).unwrap();
    let trader_a = create_token_account(&mut svm, &payer, mint_a, trader.pubkey());
    let trader_b = create_token_account(&mut svm, &payer, mint_b, trader.pubkey());
    mint_tokens(&mut svm, &payer, mint_a, trader_a, 10);

    let (pool_authority_pda, _) =
        Pubkey::find_program_address(&[b"authority", pool_state.as_ref()], &amm::id());
    let swap_accounts = amm::accounts::Swap {
        signer: trader.pubkey(),
        pool_state,
        token_a_mint: mint_a,
        token_b_mint: mint_b,
        pool_authority_pda,
        token_a_vault: vault_a,
        token_b_vault: vault_b,
        user_token_a: trader_a,
        user_token_b: trader_b,
        token_program: SPL_TOKEN,
    };

    for (amount_in, min_out, is_a_to_b, expected_balances) in [
        (10, 9, true, (0, 9, 160, 141)),
        (8, 8, false, (8, 1, 152, 149)),
    ] {
        let reserve_product_before = u128::from(read_token_balance(&svm, &vault_a))
            * u128::from(read_token_balance(&svm, &vault_b));
        let swap = Instruction::new_with_bytes(
            amm::id(),
            &amm::instruction::Swap {
                amount_in,
                min_out,
                is_a_to_b,
            }
            .data(),
            swap_accounts.to_account_metas(None),
        );
        send(&mut svm, &trader, swap).unwrap();
        let reserve_a = read_token_balance(&svm, &vault_a);
        let reserve_b = read_token_balance(&svm, &vault_b);
        assert_eq!(
            (
                read_token_balance(&svm, &trader_a),
                read_token_balance(&svm, &trader_b),
                reserve_a,
                reserve_b,
            ),
            expected_balances,
        );
        assert!(u128::from(reserve_a) * u128::from(reserve_b) >= reserve_product_before);
        assert_eq!(read_mint_supply(&svm, &lp_mint), 150);
        assert_eq!(read_token_balance(&svm, &user_lp), 100);
        assert_eq!(read_token_balance(&svm, &second_lp), 50);
    }

    for (provider, token_a, token_b, lp_account, lp_amount, payout, user_balances, remaining) in [
        (
            &payer,
            user_token_a,
            user_token_b,
            user_lp,
            100,
            (101, 99),
            (101, 99),
            (51, 50, 50),
        ),
        (
            &second_provider,
            second_a,
            second_b,
            second_lp,
            50,
            (51, 50),
            (51, 80),
            (0, 0, 0),
        ),
    ] {
        let withdraw = Instruction::new_with_bytes(
            amm::id(),
            &amm::instruction::RemoveLiquidity {
                lp_amount,
                min_a_out: payout.0,
                min_b_out: payout.1,
            }
            .data(),
            amm::accounts::RemoveLiquidity {
                signer: provider.pubkey(),
                pool_state,
                token_a_mint: mint_a,
                token_b_mint: mint_b,
                pool_authority_pda,
                token_a_vault: vault_a,
                token_b_vault: vault_b,
                lp_mint,
                user_lp_mint: lp_account,
                user_token_a: token_a,
                user_token_b: token_b,
                token_program: SPL_TOKEN,
            }
            .to_account_metas(None),
        );
        send(&mut svm, provider, withdraw).unwrap();
        assert_eq!(
            (
                read_token_balance(&svm, &token_a),
                read_token_balance(&svm, &token_b)
            ),
            user_balances
        );
        assert_eq!(read_token_balance(&svm, &lp_account), 0);
        assert_eq!(
            (
                read_token_balance(&svm, &vault_a),
                read_token_balance(&svm, &vault_b),
                read_mint_supply(&svm, &lp_mint)
            ),
            remaining
        );
    }
}

#[test]
fn test_remove_liquidity_slippage_preserves_lp_tokens() {
    let (mut svm, payer, mint_a, mint_b) = setup();
    send(&mut svm, &payer, initialize_ix(&payer, mint_a, mint_b)).unwrap();

    let program_id = amm::id();
    let (pool_state, _) =
        Pubkey::find_program_address(&[b"pool", mint_a.as_ref(), mint_b.as_ref()], &program_id);
    let (pool_authority_pda, _) =
        Pubkey::find_program_address(&[b"authority", pool_state.as_ref()], &program_id);
    let (vault_a, _) =
        Pubkey::find_program_address(&[b"vault_a", pool_state.as_ref()], &program_id);
    let (vault_b, _) =
        Pubkey::find_program_address(&[b"vault_b", pool_state.as_ref()], &program_id);
    let (lp_mint, _) =
        Pubkey::find_program_address(&[b"lp_mint", pool_state.as_ref()], &program_id);
    let user_token_a = create_token_account(&mut svm, &payer, mint_a, payer.pubkey());
    let user_token_b = create_token_account(&mut svm, &payer, mint_b, payer.pubkey());
    let user_lp = create_token_account(&mut svm, &payer, lp_mint, payer.pubkey());
    mint_tokens(&mut svm, &payer, mint_a, user_token_a, 100);
    mint_tokens(&mut svm, &payer, mint_b, user_token_b, 100);
    send(
        &mut svm,
        &payer,
        add_liquidity_ix(
            &payer,
            mint_a,
            mint_b,
            user_token_a,
            user_token_b,
            user_lp,
            100,
            100,
        ),
    )
    .unwrap();

    let accounts = amm::accounts::RemoveLiquidity {
        signer: payer.pubkey(),
        pool_state,
        token_a_mint: mint_a,
        token_b_mint: mint_b,
        pool_authority_pda,
        token_a_vault: vault_a,
        token_b_vault: vault_b,
        lp_mint,
        user_lp_mint: user_lp,
        user_token_a,
        user_token_b,
        token_program: SPL_TOKEN,
    };
    let withdraw = Instruction::new_with_bytes(
        program_id,
        &amm::instruction::RemoveLiquidity {
            lp_amount: 100,
            min_a_out: 101,
            min_b_out: 100,
        }
        .data(),
        accounts.to_account_metas(None),
    );

    let logs = send(&mut svm, &payer, withdraw).unwrap_err();
    assert!(logs.contains("Error Code: SlippageExceeded"), "{logs}");
    assert_eq!(read_token_balance(&svm, &user_lp), 100);
    assert_eq!(read_mint_supply(&svm, &lp_mint), 100);
    assert_eq!(read_token_balance(&svm, &vault_a), 100);
    assert_eq!(read_token_balance(&svm, &vault_b), 100);
}

#[test]
fn test_add_liquidity_slippage_fails() {
    let (mut svm, payer, mint_a, mint_b) = setup();

    send(&mut svm, &payer, initialize_ix(&payer, mint_a, mint_b)).unwrap();

    let (pool_state, _) =
        Pubkey::find_program_address(&[b"pool", mint_a.as_ref(), mint_b.as_ref()], &amm::id());
    let (lp_mint, _) = Pubkey::find_program_address(&[b"lp_mint", pool_state.as_ref()], &amm::id());

    let user_token_a = create_token_account(&mut svm, &payer, mint_a, payer.pubkey());
    let user_token_b = create_token_account(&mut svm, &payer, mint_b, payer.pubkey());
    let user_lp = create_token_account(&mut svm, &payer, lp_mint, payer.pubkey());

    mint_tokens(&mut svm, &payer, mint_a, user_token_a, 100);
    mint_tokens(&mut svm, &payer, mint_b, user_token_b, 100);

    // build ix with impossibly high min_lp_out to trigger slippage
    let program_id = amm::id();
    let (pool_auth, _) =
        Pubkey::find_program_address(&[b"authority", pool_state.as_ref()], &program_id);
    let (vault_a, _) =
        Pubkey::find_program_address(&[b"vault_a", pool_state.as_ref()], &program_id);
    let (vault_b, _) =
        Pubkey::find_program_address(&[b"vault_b", pool_state.as_ref()], &program_id);

    let slippage_ix = Instruction::new_with_bytes(
        program_id,
        &amm::instruction::AddLiquidity {
            amount_a: 100,
            amount_b: 100,
            min_lp_out: u64::MAX,
        }
        .data(),
        amm::accounts::AddLiquidity {
            signer: payer.pubkey(),
            pool_state,
            token_a_mint: mint_a,
            token_b_mint: mint_b,
            pool_authority_pda: pool_auth,
            token_a_vault: vault_a,
            token_b_vault: vault_b,
            lp_mint,
            user_lp_mint: user_lp,
            user_token_a,
            user_token_b,
            token_program: anchor_spl::token::ID,
        }
        .to_account_metas(None),
    );

    let logs = send(&mut svm, &payer, slippage_ix).unwrap_err();
    assert!(logs.contains("Error Code: SlippageExceeded"), "{logs}");
    assert_eq!(read_token_balance(&svm, &user_token_a), 100);
    assert_eq!(read_token_balance(&svm, &user_token_b), 100);
    assert_eq!(read_token_balance(&svm, &user_lp), 0);
    assert_eq!(read_token_balance(&svm, &vault_a), 0);
    assert_eq!(read_token_balance(&svm, &vault_b), 0);
    assert_eq!(read_mint_supply(&svm, &lp_mint), 0);
}
