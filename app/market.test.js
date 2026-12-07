import { strict as assert } from "node:assert";
import { readFileSync } from "node:fs";
import test from "node:test";
import anchor from "@anchor-lang/core";
import { createMarket, formatAmount, quoteOrder } from "./market.js";
import { createPoolInstruction } from "./solana.js";

test("demo swaps keep exact input units and separate slippage from execution", async () => {
  const market = createMarket();
  const before = market.snapshot();
  const order = { kind: "swap", amount: "0.01" };
  const quote = market.quote(order);
  assert.deepEqual(quote, {
    input: 10000000n,
    output: 1495498n,
    minimum: 1488021n,
  });
  assert.equal(formatAmount(quote.output, 6), "1.495498");
  assert.deepEqual(await market.execute(order), { signature: null });
  const after = market.snapshot();
  assert.equal(after.balances.a, before.balances.a - quote.input);
  assert.equal(after.balances.b, before.balances.b + quote.output);
  assert.equal(after.reserves.a, before.reserves.a + quote.input);
  assert.equal(after.reserves.b, before.reserves.b - quote.output);
  assert.ok(market.quote({ ...order, reverse: true }).output > 0n);
  assert.throws(
    () => market.quote({ ...order, amount: "0.0000000001" }),
    /decimal/
  );
  await assert.rejects(market.execute({ ...order, amount: "99" }), /balance/);
  assert.equal(market.snapshot(), after);
});

test("proportional deposits and redemptions match the program's base-unit rounding", () => {
  const tokens = Object.fromEntries(
    ["a", "b", "lp"].map((token) => [token, { decimals: 0 }])
  );
  const pool = { tokens, reserves: { a: 3n, b: 7n }, supply: 2n };
  assert.deepEqual(
    quoteOrder(pool, { kind: "deposit", amount: "2", secondAmount: "5" }),
    { a: 2n, b: 4n, lp: 1n, maxA: 2n, maxB: 5n, minimum: 1n, output: 1n }
  );
  assert.deepEqual(quoteOrder(pool, { kind: "withdraw", amount: "1" }), {
    a: 1n,
    b: 3n,
    lp: 1n,
    minimumA: 1n,
    minimumB: 3n,
  });
  assert.equal(
    quoteOrder(
      { ...pool, supply: 0n },
      { kind: "deposit", amount: "6", secondAmount: "2" }
    ).lp,
    9n
  );
});

test("browser transaction instructions agree with the generated Anchor IDL", async (context) => {
  let idl;
  try {
    idl = JSON.parse(
      readFileSync(new URL("../target/idl/amm.json", import.meta.url), "utf8")
    );
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    context.skip("Generate the AMM IDL with anchor build to run this check.");
    return;
  }
  const { web3, BN, Program, utils } = anchor;
  const program = new Program(idl, {
    connection: new web3.Connection("http://127.0.0.1:8899"),
  });
  const [
    signer,
    address,
    a,
    b,
    lp,
    authority,
    vaultA,
    vaultB,
    userA,
    userB,
    userLp,
  ] = Array.from({ length: 11 }, () => web3.Keypair.generate().publicKey);
  const pool = {
    address,
    mints: { a, b, lp },
    authority,
    vaults: { a: vaultA, b: vaultB },
  };
  const users = { a: userA, b: userB, lp: userLp };
  const accounts = {
    signer,
    poolState: address,
    tokenAMint: a,
    tokenBMint: b,
    poolAuthorityPda: authority,
    tokenAVault: vaultA,
    tokenBVault: vaultB,
    userTokenA: userA,
    userTokenB: userB,
    tokenProgram: utils.token.TOKEN_PROGRAM_ID,
  };
  const withLp = { ...accounts, lpMint: lp, userLpMint: userLp };
  const quotes = [
    [
      { kind: "swap", reverse: true },
      { input: 10n, minimum: 20n },
      program.methods
        .swap(new BN(10), new BN(20), false)
        .accountsStrict(accounts),
    ],
    [
      { kind: "deposit" },
      { maxA: 10n, maxB: 20n, minimum: 30n },
      program.methods
        .addLiquidity(new BN(10), new BN(20), new BN(30))
        .accountsStrict(withLp),
    ],
    [
      { kind: "withdraw" },
      { lp: 10n, minimumA: 20n, minimumB: 30n },
      program.methods
        .removeLiquidity(new BN(10), new BN(20), new BN(30))
        .accountsStrict(withLp),
    ],
  ];
  for (const [order, quote, anchorMethod] of quotes) {
    const instruction = createPoolInstruction(
      web3,
      pool,
      signer,
      users,
      order,
      quote
    );
    const expected = await anchorMethod.instruction();
    assert.equal(
      instruction.programId.toBase58(),
      expected.programId.toBase58()
    );
    assert.deepEqual(instruction.keys, expected.keys);
    assert.deepEqual(Buffer.from(instruction.data), expected.data);
  }
});
