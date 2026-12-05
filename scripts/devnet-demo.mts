import { strict as assert } from "node:assert";
import { readFileSync } from "node:fs";
import { AnchorProvider, BN, Program, utils, web3 } from "@anchor-lang/core";
import type { Idl } from "@anchor-lang/core";

const {
  Keypair,
  PublicKey,
  SystemProgram,
  Transaction,
  TransactionInstruction,
} = web3;
const tokenProgram = utils.token.TOKEN_PROGRAM_ID;

async function main() {
  const configured = AnchorProvider.env();
  const provider = new AnchorProvider(
    configured.connection,
    configured.wallet,
    {
      commitment: "confirmed",
      preflightCommitment: "confirmed",
    }
  );
  const idl: Idl = JSON.parse(readFileSync("target/idl/amm.json", "utf8"));
  const program = new Program(idl, provider);
  const payer = provider.wallet.publicKey;

  // SPL Token InitializeMint2, with zero decimals and no freeze authority.
  async function createMint() {
    const mint = Keypair.generate();
    const space = 82;
    const lamports =
      await provider.connection.getMinimumBalanceForRentExemption(space);
    await provider.sendAndConfirm(
      new Transaction().add(
        SystemProgram.createAccount({
          fromPubkey: payer,
          newAccountPubkey: mint.publicKey,
          space,
          lamports,
          programId: tokenProgram,
        }),
        new TransactionInstruction({
          programId: tokenProgram,
          keys: [{ pubkey: mint.publicKey, isSigner: false, isWritable: true }],
          data: Buffer.concat([
            Buffer.from([20, 0]),
            payer.toBuffer(),
            Buffer.from([0]),
          ]),
        })
      ),
      [mint]
    );
    return mint.publicKey;
  }

  async function createTokenAccount(
    owner: web3.PublicKey,
    mint: web3.PublicKey
  ) {
    const account = utils.token.associatedAddress({ mint, owner });
    await provider.sendAndConfirm(
      new Transaction().add(
        new TransactionInstruction({
          programId: utils.token.ASSOCIATED_PROGRAM_ID,
          keys: [
            { pubkey: payer, isSigner: true, isWritable: true },
            { pubkey: account, isSigner: false, isWritable: true },
            ...[owner, mint, SystemProgram.programId, tokenProgram].map(
              (pubkey) => ({
                pubkey,
                isSigner: false,
                isWritable: false,
              })
            ),
          ],
          data: Buffer.from([1]), // CreateIdempotent
        })
      )
    );
    return account;
  }

  async function mintTokens(
    mint: web3.PublicKey,
    account: web3.PublicKey,
    amount: number
  ) {
    const data = Buffer.alloc(9);
    data[0] = 7; // SPL Token MintTo
    data.writeBigUInt64LE(BigInt(amount), 1);
    await provider.sendAndConfirm(
      new Transaction().add(
        new TransactionInstruction({
          programId: tokenProgram,
          keys: [
            { pubkey: mint, isSigner: false, isWritable: true },
            { pubkey: account, isSigner: false, isWritable: true },
            { pubkey: payer, isSigner: true, isWritable: false },
          ],
          data,
        })
      )
    );
  }

  const [tokenAMint, tokenBMint] = [
    await createMint(),
    await createMint(),
  ].sort((a, b) => Buffer.compare(a.toBuffer(), b.toBuffer()));
  const pda = (seed: string, ...keys: web3.PublicKey[]) =>
    PublicKey.findProgramAddressSync(
      [Buffer.from(seed), ...keys.map((key) => key.toBuffer())],
      program.programId
    )[0];
  const poolState = pda("pool", tokenAMint, tokenBMint);
  const lpMint = pda("lp_mint", poolState);
  const poolAccounts = {
    poolState,
    tokenAMint,
    tokenBMint,
    poolAuthorityPda: pda("authority", poolState),
    tokenAVault: pda("vault_a", poolState),
    tokenBVault: pda("vault_b", poolState),
    tokenProgram,
  };

  const init = await program.methods
    .initialize()
    .accountsStrict({
      ...poolAccounts,
      signer: payer,
      lpMint,
      reversePoolState: pda("pool", tokenBMint, tokenAMint),
      systemProgram: SystemProgram.programId,
    })
    .rpc();
  console.log("Pool", poolState.toBase58(), init);

  const second = Keypair.generate();
  const trader = Keypair.generate();
  async function participant(
    signer: web3.PublicKey,
    amountA: number,
    amountB: number
  ) {
    const userTokenA = await createTokenAccount(signer, tokenAMint);
    const userTokenB = await createTokenAccount(signer, tokenBMint);
    if (amountA > 0) await mintTokens(tokenAMint, userTokenA, amountA);
    if (amountB > 0) await mintTokens(tokenBMint, userTokenB, amountB);
    return { ...poolAccounts, signer, userTokenA, userTokenB };
  }
  const firstProvider = {
    ...(await participant(payer, 100, 100)),
    lpMint,
    userLpMint: await createTokenAccount(payer, lpMint),
  };
  const secondProvider = {
    ...(await participant(second.publicKey, 50, 80)),
    lpMint,
    userLpMint: await createTokenAccount(second.publicKey, lpMint),
  };
  const traderAccounts = await participant(trader.publicKey, 10, 0);

  console.log(
    "First deposit",
    await program.methods
      .addLiquidity(new BN(100), new BN(100), new BN(100))
      .accountsStrict(firstProvider)
      .rpc()
  );
  console.log(
    "Second deposit",
    await program.methods
      .addLiquidity(new BN(50), new BN(80), new BN(50))
      .accountsStrict(secondProvider)
      .signers([second])
      .rpc()
  );
  console.log(
    "Swap A to B",
    await program.methods
      .swap(new BN(10), new BN(9), true)
      .accountsStrict(traderAccounts)
      .signers([trader])
      .rpc()
  );
  console.log(
    "Swap B to A",
    await program.methods
      .swap(new BN(8), new BN(8), false)
      .accountsStrict(traderAccounts)
      .signers([trader])
      .rpc()
  );
  console.log(
    "First withdrawal",
    await program.methods
      .removeLiquidity(new BN(100), new BN(101), new BN(99))
      .accountsStrict(firstProvider)
      .rpc()
  );
  console.log(
    "Second withdrawal",
    await program.methods
      .removeLiquidity(new BN(50), new BN(51), new BN(50))
      .accountsStrict(secondProvider)
      .signers([second])
      .rpc()
  );

  for (const [account, expected] of [
    [firstProvider.userTokenA, "101"],
    [firstProvider.userTokenB, "99"],
    [secondProvider.userTokenA, "51"],
    [secondProvider.userTokenB, "80"],
    [traderAccounts.userTokenA, "8"],
    [traderAccounts.userTokenB, "1"],
    [poolAccounts.tokenAVault, "0"],
    [poolAccounts.tokenBVault, "0"],
  ] as const) {
    const balance = await provider.connection.getTokenAccountBalance(
      account,
      "confirmed"
    );
    assert.equal(balance.value.amount, expected, account.toBase58());
  }
  const supply = await provider.connection.getTokenSupply(lpMint, "confirmed");
  assert.equal(supply.value.amount, "0");
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
