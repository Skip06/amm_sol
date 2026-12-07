# Solana AMM — Automated Market Maker

A constant-product AMM (like Uniswap v2) built on Solana using the [Anchor](https://www.anchor-lang.com/) framework. Supports permissionless pool creation, liquidity provision, and token swapping entirely on-chain.

## Web app

Install the project’s JavaScript dependencies with `yarn install --frozen-lockfile` and start the frontend with `npm run dev`. Open [Current at localhost](http://127.0.0.1:5173/). The demo starts with sample tokens and lets you swap, deposit, and withdraw without a wallet. Reload to start over.

For a real transaction, choose Devnet or Localnet in the wallet dialog, enter an existing pool’s address, and connect a compatible injected Solana wallet. The pool must belong to this AMM program. The connected account needs the pool’s SPL tokens and SOL for fees. Localnet expects a validator on port 8899. The interface reads associated token accounts and creates missing receiving accounts at the signer’s expense. See the [devnet demo script](scripts/devnet-demo.mts) for pool creation and funding.

Run `npm run build` to create the static site in `dist/`, and `npm run test:frontend` to check the frontend quote and transaction logic. See [the design specification](app/DESIGN.md) for the reference analysis and visual system.

![Architecture](./arch.png)


**Its on devnet :**
[devnet](https://explorer.solana.com/address/EMAiaRobF5d2Q6uqj3i5gk3SfKrWzb8EKBePVrBuLWn3/domains?cluster=devnet) 

---

## How It Works

The AMM is built around a single core idea: **x \* y = k** (constant-product formula).

- `x` = reserve of Token A in the pool
- `y` = reserve of Token B in the pool
- `k` = the reserve product, which can increase with retained fees and rounding but cannot decrease during a successful swap

This means as you buy Token A, its price rises because the supply in the pool shrinks, and vice versa — no order book needed.

---

## Architecture

### Key Components

| Component | What it is | Role |
|---|---|---|
| **AMM Program** | Stateless on-chain code | Executes logic (swap, liquidity, math). Has no memory of its own. |
| **Pool State Account** | On-chain account (PDA) | The AMM's memory. Stores mint addresses, vault addresses, bumps. |
| **Vault A / Vault B** | SPL Token Accounts (PDAs) | Hold the actual token reserves. Locked under Pool Authority PDA. |
| **Pool Authority PDA** | Program-Derived Address | Program-controlled identity. Signs CPIs via `invoke_signed`. No private key. |
| **LP Mint** | SPL Mint (PDA) | Minted to LPs on deposit, burned on withdrawal. Represents pool share. |
| **Math Module** | Pure Rust functions | `quote_liquidity_deposit`, `calculate_swap_amount_out` |

### Why a PDA for authority?

Programs cannot produce signatures. But the SPL Token Program requires a signer when moving tokens. The solution:

```
Program proves seeds
       ↓
Runtime verifies PDA
       ↓
Runtime grants signer privilege
       ↓
Token Program accepts authority ✓
```

The **Pool Authority PDA** is the legal identity the AMM uses to control all vaults and the LP mint — without ever needing a private key.

---

## Instructions

### `initialize`
Creates a new pool for two distinct mints. Sort the mints by their raw public key bytes in ascending order before deriving the pool PDA. Pass `reverse_pool_state`, derived from the same seeds with the mints reversed, so the program can reject a new pool when a legacy pool already exists for that pair.

To find a pool, check both addresses. Existing pools keep their stored mint order for deposits, swaps, and withdrawals. If both addresses already exist, select the intended pool by address.

- Derives and creates: `pool_state`, `pool_authority_pda`, `lp_mint`, `vault_a`, `vault_b`
- Seeds for `pool_state`: `["pool", token_a_mint, token_b_mint]`
- Seeds for authority: `["authority", pool_state]`
- Anyone can call this — pools are permissionless

### `add_liquidity(amount_a, amount_b, min_lp_out)`
Deposits tokens into the pool and mints LP tokens to the user. The amounts are maximums in base units.

**LP calculation:**
- **When LP supply is zero:** `lp = floor(sqrt((reserve_a + amount_a) * (reserve_b + amount_b)))`. The depositor must contribute both tokens, and any tokens already in the vaults are included in the liquidity backing the initial shares.
- **Subsequent deposits:** the program rounds down the LP shares allowed by each maximum and takes the smaller result. It transfers `ceil(lp * reserve / lp_supply)` for each token and leaves any excess in the user’s account. Zero inputs and zero LP output are rejected.

Slippage protection via `min_lp_out` — reverts with `SlippageExceeded` if the LP minted is below the minimum.

### `swap(amount_in, min_amount_out, a_to_b)`
Swaps one token for the other using the constant-product formula with a **0.3% fee**.

```
amount_out = floor(reserve_out * amount_in * 997 / (reserve_in * 1000 + amount_in * 997))
```

The swap checks `min_amount_out` and rejects empty reserves or an output that rounds down to zero.

### `remove_liquidity(lp_amount, min_a_out, min_b_out)`
Burns LP tokens and returns proportional reserves to the user.

```
amount_a = floor(lp_amount * reserve_a / lp_supply)
amount_b = floor(lp_amount * reserve_b / lp_supply)
```

Slippage protection on both sides via `min_a_out` / `min_b_out`.

---

## Account Seeds (PDAs)

```
pool_state        = ["pool",      token_a_mint, token_b_mint]
pool_authority    = ["authority", pool_state]
lp_mint           = ["lp_mint",   pool_state]
vault_a           = ["vault_a",   pool_state]
vault_b           = ["vault_b",   pool_state]
```

---

## Project Structure

```
programs/amm/src/
├── lib.rs                  # Anchor entrypoints (declare_id!, #[program])
├── state.rs                # PoolState account struct
├── constants.rs            # PDA seeds (POOL_SEED, AUTHORITY_SEED, ...)
├── math.rs                 # Pure math: LP calculation, swap formula, unit tests
├── error.rs                # Custom error codes (SlippageExceeded, Overflow, ...)
├── instructions.rs         # mod declarations
└── instructions/
    ├── initialize.rs       # Pool creation
    ├── add_liquidity.rs    # Deposit + LP mint
    ├── swap.rs             # Token swap
    └── remove_liquidity.rs # Withdraw + LP burn

programs/amm/tests/
├── test_initialize.rs      # Pool init + duplicate init guard
└── test_add_liquidity.rs   # Deposit + LP verification + slippage guard
```

---

## Testing

Tests run against [LiteSVM](https://github.com/LiteSVM/litesvm) — a fast, in-process Solana runtime. No validator needed.

```bash
# Build the program first
anchor build

# Run all tests
cargo test

# Run specific test file
cargo test --test test_initialize
cargo test --test test_add_liquidity
```

> **Note:** `spl-token` v8 uses `solana-instruction` v2.x internally, which conflicts with LiteSVM's v3.x. All SPL token instructions in tests are built manually using `Instruction::new_with_bytes` to avoid this.

CI checks Rust formatting, builds a fresh SBF artifact, and runs the Rust and LiteSVM tests.

### TypeScript demo

With Node.js 22.18 or later, install the JavaScript dependencies and regenerate the IDL. Point the demo at a cluster running the matching AMM program and a funded wallet. The script creates two new test mints and a pool, deposits from two providers, swaps in both directions, and checks the balances after both providers withdraw.

```bash
yarn install --frozen-lockfile
anchor idl build --out target/idl/amm.json -- --locked
ANCHOR_PROVIDER_URL=https://api.devnet.solana.com \
  ANCHOR_WALLET="$HOME/.config/solana/id.json" \
  node scripts/devnet-demo.mts
```

---

## Math

### Constant Product

```
x * y = k
```

### Swap Output (with 0.3% fee)

```
amount_out = floor(reserve_out × amount_in × 997 / (reserve_in × 1000 + amount_in × 997))
```

### LP Tokens Minted

```
# When LP supply is zero
lp = floor(sqrt((reserve_a + amount_a) × (reserve_b + amount_b)))

# Subsequent deposits
lp = min(
    amount_a × lp_supply / reserve_a,
    amount_b × lp_supply / reserve_b
)
```

### LP Redemption

```
redeem_a = lp_amount × reserve_a / lp_supply
redeem_b = lp_amount × reserve_b / lp_supply
```

---

## Built With

- [Anchor](https://www.anchor-lang.com/) — Solana smart contract framework
- [LiteSVM](https://github.com/LiteSVM/litesvm) — Fast in-process Solana test runtime
- [SPL Token](https://spl.solana.com/token) — Solana's standard token program
