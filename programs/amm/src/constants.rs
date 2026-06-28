use anchor_lang::prelude::*;

#[constant]
pub const POOL_SEED: &[u8] = b"pool";
pub const AUTHORITY_SEED: &[u8] = b"authority";
pub const LP_MINT_SEED: &[u8] = b"lp_mint";
pub const VAULT_A_SEED: &[u8] = b"vault_a";
pub const VAULT_B_SEED: &[u8] = b"vault_b";

/*
 * 1. AMM Program
 
 Pure code.
 
 Swap logic
 Liquidity logic
 LP mint logic
 
 It has:
 
 no memory
 no storage
 no private key
 cannot sign
 
 It wakes up when a transaction arrives, executes, and disappears.
 
 2. Pool State Account
 
 The AMM's memory.
 
 Stores:
 
 token_a_mint
 token_b_mint
 vault_a
 vault_b
 lp_mint
 pool_authority_pda
 fee
 bump
 
 Without it, the AMM wouldn't know which pool it's operating on.
 
 Think:
 
 AMM Program = Chef
 Pool State  = Recipe Card
 3. Vaults
 
 Token accounts holding liquidity.
 
 Vault A = SOL
 Vault B = USDC
 
 These are the actual funds.
 
 4. Pool Authority PDA
 
 The "identity" that controls the vaults and LP mint.
 
 Pool Authority PDA
       │
       ├── authority of Vault A
       ├── authority of Vault B
       └── authority of LP Mint
 
 No private key exists.
 
 Only the AMM program can act as it via:
 
 invoke_signed(...)
 Why not make the AMM Program the authority?
 
 Because the Token Program asks:
 
 Did the authority sign?
 
 Authorities must be pubkeys capable of proving authorization.
 
 Programs cannot produce signatures.
 
 So this fails conceptually:
 
 vault authority = AMM Program
 
 The Token Program would ask:
 
 Where is the signature?
 
 There isn't one.
 
 Why PDA works
 
 A PDA also has no private key.
 
 But Solana runtime has a special rule:
 
 Program proves seeds
        ↓
 Runtime verifies PDA
        ↓
 Runtime grants signer privilege
 
 So the PDA becomes a program-controlled identity.
 
 How User and Program Are Connected
 
 Mantasha sends:
 
 Transaction
    │
    ├── her wallet
    ├── pool state
    ├── vaults
    ├── PDA
    └── token accounts
 
 The AMM doesn't "know" Mantasha beforehand.
 
 The transaction hands everything to the AMM.
 
 The AMM reads Pool State and verifies:
 
 Did user pass correct vaults?
 Did user pass correct PDA?
 
 using Pool State as the source of truth.
 
 Complete Story
 Mantasha wants to swap 10 SOL
             │
             ▼
 AMM Program wakes up
             │
             ▼
 Reads Pool State
             │
             ▼
 Learns:
 - vaults
 - fee
 - LP mint
 - PDA
             │
             ▼
 Verifies accounts passed by user
             │
             ▼
 Computes swap output
             │
             ▼
 Calls Token Program
             │
             ▼
 Token Program asks:
 "Who authorizes moving vault funds?"
             │
             ▼
 AMM uses invoke_signed
             │
             ▼
 Runtime verifies PDA seeds
             │
             ▼
 PDA receives signer privilege
             │
             ▼
 Token Program accepts authority
             │
             ▼
 Tokens move
 Final One-Line Summary
 
 The AMM program is the brain, the Pool State is the memory, the Vaults hold the money,
 and the Pool Authority PDA is the legal identity that the brain uses to control the money. 
 The program itself cannot be the authority because programs cannot produce signatures,
 while a PDA can receive signer privileges through invoke_signed.
 */