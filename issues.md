The most urgent issue is that a normal deposit currently fails at runtime. After that, the biggest risks are incorrect LP accounting, withdrawals without minimum-output protection, and tests that can pass for the wrong reason. Here’s what each issue looks like in practice. Token amounts below are in base units.

## 1. On-chain stack failures

The Solana SBF build reported that Swap::try_accounts, the function Anchor generates to validate swap accounts, accessed a stack offset of 4,320 bytes against a 4,096-byte limit. The build still emitted a binary. In LiteSVM, the normal add_liquidity test separately failed with a stack access violation. The compiler diagnostic identifies the swap validator. The deposit failure still needs to be traced to its exact function.

There’s also an easy improvement to the swap account list. Someone swapping A for B currently has to pass a token account for the pool’s LP mint, even though the swap handler never uses it. Removing both unused LP accounts simplifies the client and reduces the work Anchor’s validator has to do. Rebuild and run both instructions to verify the fix. Swap account list · Deposit test

## 2. The first deposit can mint the wrong number of LP tokens

For an initial deposit of 10 A and 10 B, the code mints 10 × 10 = 100 LP units. The geometric mean described in the README is √(10 × 10) = 10. The first provider owns the same fraction of the pool either way if they receive all the shares. The practical problem is that the product grows quickly and the code silently narrows it to u64.

For example, 10 billion base units of each token gives a product of 10²⁰, which exceeds u64::MAX. The multiplication fits in u128, but the final as u64 discards the upper bits. Use an integer square root and checked conversions. Also define what happens if the vaults already hold tokens when LP supply is zero, since the current bootstrap calculation only considers the new deposit. LP math · README formula

## 3. An imbalanced deposit can pay more than its LP shares justify

Suppose a pool has 1,000 A, 1,000 B, and 1,000 LP units outstanding. A user offers 100 A and 500 B. The program calculates:

- A supports 100 × 1,000 ÷ 1,000 = 100 new LP units.
- B supports 500 × 1,000 ÷ 1,000 = 500 new LP units.
- The user receives 100 LP units, but the program transfers all 100 A and 500 B.

At the current 1:1 ratio, 100 A and 100 B would mint the same 100 LP units. The extra 400 B stays in the pool and changes its price. min_lp_out alone cannot prevent this because the user still received the expected LP amount. Treat the supplied amounts as maximums and transfer the amounts required at the pool ratio. Check for zero inputs and zero shares before transferring, since a zero-share result can currently satisfy min_lp_out = 0. Deposit handler

## 4. Withdrawal lacks minimum outputs and can reject valid amounts

Imagine your wallet quotes 100 A and 100 B for burning your LP tokens. Someone swaps before your withdrawal lands, and your share is now worth 80 A and 125 B. The current instruction gives you no way to say “reject this if I receive less than 95 A.” The README already describes per-token minimums, so enforce both before burning the LP tokens.

There’s a separate arithmetic problem. If you redeem 10 billion LP units against a reserve and total LP supply of 10 billion units each, the correct payout is 10 billion. But the code multiplies first in u64, where 10 billion × 10 billion overflows. Use u128 for the intermediate, and return a typed error when LP supply is zero instead of unwrapping the division. Withdrawal handler · Documented API

## 5. Swap rounding can turn a small trade into zero output

Suppose the reserves are 1,000 A and 2,000 B and someone swaps 1 base unit of A. The code computes 1 × 997 ÷ 1,000 with integer division, which rounds the effective input down to zero before pricing the trade. Keeping the fee fraction through the quote gives roughly 1.99 B base units, which rounds down to 1 at the end.

With min_out = 0, the current zero-output quote can pass the slippage check. Empty reserves also need an explicit check because the math assumes a funded pool. Preserve fee precision with overflow-safe arithmetic, reject zero-output swaps, and test that the reserve product never decreases on a successful swap. For example, with reserves of 1,000 A and 1,000 B, taking in 100 A and paying out 90 B raises the product from 1,000,000 to 1,001,000. Fees retained in the pool and rounding can increase k, so the README should describe it as nondecreasing across swaps. Swap math · Slippage check

## 6. Pool identity needs a clear rule

The pool address is derived from the mint addresses in the order supplied. A/B and B/A therefore produce different pool addresses. If the intended design is one pool per pair, this makes discovery ambiguous and can split liquidity. Define a canonical mint order for new pools and account for existing addresses before changing the seed rules. Also reject a pair with the same mint on both sides, since trading A for A serves no purpose in this AMM. Pool initialization

## 7. The tests can give false confidence

The current slippage test checks res.is_err(). A correct SlippageExceeded error and a runtime stack violation both satisfy that assertion. The initialization test similarly checks pool.lp_mint == pool.lp_mint, which cannot catch an incorrect stored address. Compare the LP mint against the independently derived PDA, and have the slippage test assert the exact error and verify that balances and LP supply stayed unchanged.

The largest coverage gap is the full lifecycle. Add a test where two users deposit, a trader swaps in both directions, and the providers withdraw. Check user balances, vault balances, and LP supply after each step. CI should build a fresh .so for those tests and run cargo fmt --check, which currently reports formatting differences. Once that flow passes, a small TypeScript devnet demo can exercise the same path through the public client. Slippage assertion · Initialization assertion · Devnet demo requirement
