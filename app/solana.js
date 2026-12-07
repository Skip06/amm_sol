const NETWORKS = {
  devnet: "https://api.devnet.solana.com",
  localnet: "http://127.0.0.1:8899",
};
const PROGRAM_ID = "EMAiaRobF5d2Q6uqj3i5gk3SfKrWzb8EKBePVrBuLWn3";
const TOKEN_PROGRAM = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
const ASSOCIATED_PROGRAM = "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL";
const POOL_DISCRIMINATOR = [247, 237, 227, 245, 215, 195, 222, 70];
const DISCRIMINATORS = {
  swap: [248, 198, 158, 145, 225, 117, 135, 200],
  deposit: [181, 157, 89, 67, 143, 182, 52, 72],
  withdraw: [80, 85, 209, 72, 24, 206, 177, 108],
};
const TOKEN_SYMBOLS = {
  So11111111111111111111111111111111111111112: "wSOL",
  "4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU": "USDC",
};
const COMMITMENT = "confirmed";

let library;
async function web3() {
  // The existing Solana dependency ships a self-contained browser build.
  library ??= new Promise((resolve, reject) => {
    const script = document.createElement("script");
    script.src = new URL("./solana-web3.js", import.meta.url).href;
    script.onload = () => resolve(globalThis.solanaWeb3);
    script.onerror = () => {
      library = null;
      script.remove();
      reject(new Error("Could not load the Solana client. Try again."));
    };
    document.head.append(script);
  });
  return library;
}

function walletProvider() {
  const provider =
    globalThis.phantom?.solana ?? globalThis.solflare ?? globalThis.solana;
  if (!provider?.connect || !provider?.signTransaction) {
    throw new Error(
      "Open this app in a browser with a Solana wallet installed."
    );
  }
  return provider;
}

const meta = (pubkey, isWritable = false, isSigner = false) => ({
  pubkey,
  isWritable,
  isSigner,
});

function accountKeyAt(PublicKey, data, index) {
  return new PublicKey(data.subarray(8 + index * 32, 40 + index * 32));
}

function atomic(data, offset) {
  return new DataView(
    data.buffer,
    data.byteOffset,
    data.byteLength
  ).getBigUint64(offset, true);
}

function associatedAddress(web, mint, owner) {
  return web.PublicKey.findProgramAddressSync(
    [
      owner.toBytes(),
      new web.PublicKey(TOKEN_PROGRAM).toBytes(),
      mint.toBytes(),
    ],
    new web.PublicKey(ASSOCIATED_PROGRAM)
  )[0];
}

function createAssociatedAccount(web, payer, account, mint) {
  return new web.TransactionInstruction({
    programId: new web.PublicKey(ASSOCIATED_PROGRAM),
    keys: [
      meta(payer, true, true),
      meta(account, true),
      meta(payer),
      meta(mint),
      meta(web.SystemProgram.programId),
      meta(new web.PublicKey(TOKEN_PROGRAM)),
    ],
    data: Uint8Array.of(1), // CreateIdempotent
  });
}

export function createPoolInstruction(
  web,
  pool,
  signer,
  users,
  request,
  quote
) {
  const { kind, reverse } = request;
  const data = new Uint8Array(kind === "swap" ? 25 : 32);
  data.set(DISCRIMINATORS[kind]);
  const writer = new DataView(data.buffer);
  const values =
    kind === "swap"
      ? [quote.input, quote.minimum]
      : kind === "deposit"
      ? [quote.maxA, quote.maxB, quote.minimum]
      : [quote.lp, quote.minimumA, quote.minimumB];
  values.forEach((value, index) =>
    writer.setBigUint64(8 + index * 8, value, true)
  );
  if (kind === "swap") writer.setUint8(24, reverse ? 0 : 1);

  const keys = [
    meta(signer, true, true),
    meta(pool.address, true),
    meta(pool.mints.a),
    meta(pool.mints.b),
    meta(pool.authority),
    meta(pool.vaults.a, true),
    meta(pool.vaults.b, true),
  ];
  if (kind !== "swap")
    keys.push(meta(pool.mints.lp, true), meta(users.lp, true));
  keys.push(
    meta(users.a, true),
    meta(users.b, true),
    meta(new web.PublicKey(TOKEN_PROGRAM))
  );
  return new web.TransactionInstruction({
    programId: new web.PublicKey(PROGRAM_ID),
    keys,
    data,
  });
}

export async function openPool({ mode, address }, shouldConnect) {
  if (!Object.hasOwn(NETWORKS, mode))
    throw new Error("Choose a Solana network.");
  const web = await web3();
  const { PublicKey, Connection, Transaction } = web;
  let poolAddress;
  try {
    poolAddress = new PublicKey(address.trim());
  } catch {
    throw new Error("Enter a valid Solana pool address.");
  }

  const connection = new Connection(NETWORKS[mode], COMMITMENT);
  const program = new PublicKey(PROGRAM_ID);
  const tokenProgram = new PublicKey(TOKEN_PROGRAM);
  const record = await connection.getAccountInfo(poolAddress);
  if (
    !record?.owner.equals(program) ||
    record.data.length < 203 ||
    !POOL_DISCRIMINATOR.every((value, index) => record.data[index] === value)
  ) {
    throw new Error(
      "No pool for this AMM was found at that address and network."
    );
  }

  const key = (index) => accountKeyAt(PublicKey, record.data, index);
  const pool = {
    address: poolAddress,
    mints: { a: key(0), b: key(1), lp: key(2) },
    authority: key(3),
    vaults: { a: key(4), b: key(5) },
  };
  const expected = PublicKey.findProgramAddressSync(
    [
      new TextEncoder().encode("pool"),
      pool.mints.a.toBytes(),
      pool.mints.b.toBytes(),
    ],
    program
  )[0];
  if (!expected.equals(poolAddress))
    throw new Error("This pool address is invalid.");

  let provider = null;
  let owner = null;
  if (shouldConnect) {
    provider = walletProvider();
    const result = await provider.connect();
    owner = new PublicKey((result?.publicKey ?? provider.publicKey).toString());
  }

  function userAccounts(signer) {
    return Object.fromEntries(
      Object.entries(pool.mints).map(([key, mint]) => [
        key,
        associatedAddress(web, mint, signer),
      ])
    );
  }

  function tokenAmount(account, mint, authority) {
    if (
      !account?.owner.equals(tokenProgram) ||
      account.data.length !== 165 ||
      !new PublicKey(account.data.subarray(0, 32)).equals(mint) ||
      !new PublicKey(account.data.subarray(32, 64)).equals(authority)
    ) {
      throw new Error("An SPL token account for this pool could not be read.");
    }
    return atomic(account.data, 64);
  }

  async function read(signer) {
    const users = signer ? Object.values(userAccounts(signer)) : [];
    const [mintA, mintB, mintLp, vaultA, vaultB, userA, userB, userLp] =
      await connection.getMultipleAccountsInfo(
        [...Object.values(pool.mints), ...Object.values(pool.vaults), ...users],
        COMMITMENT
      );
    const token = (account, publicKey, fallback) => {
      if (!account?.owner.equals(tokenProgram) || account.data.length !== 82) {
        throw new Error("An SPL token mint for this pool could not be read.");
      }
      const address = publicKey.toBase58();
      return {
        symbol: TOKEN_SYMBOLS[address] ?? fallback,
        address,
        decimals: account.data[44],
      };
    };
    return {
      mode,
      address: poolAddress.toBase58(),
      account: signer?.toBase58() ?? null,
      tokens: {
        a: token(mintA, pool.mints.a, "Token A"),
        b: token(mintB, pool.mints.b, "Token B"),
        lp: token(mintLp, pool.mints.lp, "LP"),
      },
      reserves: {
        a: tokenAmount(vaultA, pool.mints.a, pool.authority),
        b: tokenAmount(vaultB, pool.mints.b, pool.authority),
      },
      supply: atomic(mintLp.data, 36),
      balances: signer
        ? {
            a: userA ? tokenAmount(userA, pool.mints.a, signer) : 0n,
            b: userB ? tokenAmount(userB, pool.mints.b, signer) : 0n,
            lp: userLp ? tokenAmount(userLp, pool.mints.lp, signer) : 0n,
          }
        : null,
    };
  }

  let state = await read(owner);
  let listener;
  function handleDisconnect() {
    // Treat account changes as a disconnect, including while awaiting approval.
    owner = null;
    state = { ...state, account: null, balances: null };
    listener?.(state);
  }

  async function refresh() {
    const signer = owner;
    const fresh = await read(signer);
    if (owner === signer) state = fresh;
    return state;
  }

  return {
    state,
    watch(update) {
      listener = update;
      provider?.on?.("disconnect", handleDisconnect);
      provider?.on?.("accountChanged", handleDisconnect);
    },
    close() {
      listener = null;
      provider?.removeListener?.("disconnect", handleDisconnect);
      provider?.removeListener?.("accountChanged", handleDisconnect);
    },
    async execute(request, quote) {
      const signer = owner;
      if (!signer) throw new Error("Connect your wallet to continue.");
      const users = userAccounts(signer);
      const blockhash = await connection.getLatestBlockhash(COMMITMENT);
      const tx = new Transaction({ feePayer: signer, ...blockhash });
      const outputs =
        request.kind === "swap"
          ? [request.reverse ? "a" : "b"]
          : request.kind === "deposit"
          ? ["lp"]
          : ["a", "b"];
      for (const key of outputs) {
        tx.add(
          createAssociatedAccount(web, signer, users[key], pool.mints[key])
        );
      }
      tx.add(createPoolInstruction(web, pool, signer, users, request, quote));

      const signed = await provider.signTransaction(tx);
      if (owner !== signer)
        throw new Error("The wallet changed. Reconnect before retrying.");
      const signature = await connection.sendRawTransaction(
        signed.serialize(),
        {
          preflightCommitment: COMMITMENT,
        }
      );
      let confirmation;
      try {
        confirmation = await connection.confirmTransaction(
          { signature, ...blockhash },
          COMMITMENT
        );
      } catch {
        throw new Error(
          `Confirmation unavailable. Check transaction ${signature} before retrying.`
        );
      }
      if (confirmation.value.err) {
        throw new Error(`Transaction failed. Signature: ${signature}`);
      }

      // A successful submission remains successful if the follow-up RPC read fails.
      let fresh = null;
      try {
        fresh = await refresh();
      } catch {
        fresh = null;
      }
      return { signature, state: fresh };
    },
  };
}
