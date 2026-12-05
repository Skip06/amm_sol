use {
    amm::state::PoolState,
    anchor_lang::{
        prelude::Pubkey, solana_program::instruction::Instruction, AccountDeserialize,
        InstructionData, Space, ToAccountMetas,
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
// So we build InitializeMint manually. Layout: [ix=0, decimals, mint_authority (32 bytes), freeze=0]
fn init_mint_ix(mint: Pubkey, authority: Pubkey) -> Instruction {
    let mut data = vec![0 as u8, 9];
    data.extend_from_slice(authority.as_ref());
    data.push(0u8);
    Instruction::new_with_bytes(
        SPL_TOKEN,
        &data,
        vec![
            anchor_lang::solana_program::instruction::AccountMeta::new(mint, false), // pubkey, is_signer, writable
            anchor_lang::solana_program::instruction::AccountMeta::new_readonly(SYSVAR_RENT, false),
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

    // Create and initialise both mints in one transaction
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

fn read_pool_state(svm: &LiteSVM, pool_state: &Pubkey) -> PoolState {
    let account = svm.get_account(pool_state).expect("pool_state not found");
    PoolState::try_deserialize(&mut account.data.as_slice()).unwrap()
}

#[test]
fn test_initialize() {
    let (mut svm, payer, mint_a, mint_b) = setup();

    send(&mut svm, &payer, initialize_ix(&payer, mint_a, mint_b)).unwrap();

    let (pool_state, _) =
        Pubkey::find_program_address(&[b"pool", mint_a.as_ref(), mint_b.as_ref()], &amm::id());
    let pool = read_pool_state(&svm, &pool_state);
    assert_eq!(pool.token_a_mint, mint_a);
    assert_eq!(pool.token_b_mint, mint_b);
    let (expected_lp_mint, expected_bump) =
        Pubkey::find_program_address(&[b"lp_mint", pool_state.as_ref()], &amm::id());
    assert_eq!(pool.lp_mint, expected_lp_mint);
    assert_eq!(pool.lp_mint_bump, expected_bump);
}

#[test]
fn test_initialize_rejects_reversed_and_identical_mints() {
    let (mut svm, payer, mint_a, mint_b) = setup();
    for (first, second, error) in [
        (mint_b, mint_a, "NonCanonicalMintOrder"),
        (mint_a, mint_a, "IdenticalPoolMints"),
    ] {
        let logs = send(&mut svm, &payer, initialize_ix(&payer, first, second)).unwrap_err();
        assert!(logs.contains(&format!("Error Code: {error}")), "{logs}");
        let (address, _) =
            Pubkey::find_program_address(&[b"pool", first.as_ref(), second.as_ref()], &amm::id());
        assert!(svm.get_account(&address).is_none());
    }
    send(&mut svm, &payer, initialize_ix(&payer, mint_a, mint_b)).unwrap();
}

#[test]
fn test_initialize_rejects_pair_with_legacy_pool() {
    let (mut svm, payer, mint_a, mint_b) = setup();
    let (legacy_pool, _) =
        Pubkey::find_program_address(&[b"pool", mint_b.as_ref(), mint_a.as_ref()], &amm::id());
    let data = vec![0; 8 + PoolState::INIT_SPACE];
    svm.set_account(
        legacy_pool,
        solana_account::Account {
            lamports: svm.minimum_balance_for_rent_exemption(data.len()),
            data,
            owner: amm::id(),
            executable: false,
            rent_epoch: 0,
        },
    )
    .unwrap();

    let logs = send(&mut svm, &payer, initialize_ix(&payer, mint_a, mint_b)).unwrap_err();
    assert!(logs.contains("Error Code: LegacyPoolExists"), "{logs}");
}
