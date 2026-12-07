const MAX_U64 = (1n << 64n) - 1n;
const BASIS_POINTS = 10000n;

function demo() {
  return {
    mode: "demo",
    address: null,
    account: null,
    tokens: {
      a: { symbol: "SOL", decimals: 9, address: null },
      b: { symbol: "USDC", decimals: 6, address: null },
      lp: { symbol: "LP", decimals: 9, address: null },
    },
    reserves: { a: 8400000000000n, b: 1260000000000n },
    balances: { a: 12500000000n, b: 2500000000n, lp: 5000000000n },
    supply: 3240000000000n,
  };
}

function u64(amount) {
  if (amount > MAX_U64) throw new Error("Amount exceeds the program limit.");
  return amount;
}

function parseAmount(value, decimals) {
  const text = String(value ?? "").trim();
  if (!/^(?:\d+(?:\.\d*)?|\.\d+)$/.test(text) || text.length > 280) {
    throw new Error("Enter a positive amount.");
  }
  const [whole, fraction = ""] = text.split(".");
  if (fraction.length > decimals) {
    throw new Error(`This token supports up to ${decimals} decimal places.`);
  }
  const amount = u64(BigInt((whole || "0") + fraction.padEnd(decimals, "0")));
  if (amount === 0n) throw new Error("Enter a positive amount.");
  return amount;
}

export function formatAmount(amount, decimals, maxFractionDigits = decimals) {
  const digits = amount.toString().padStart(decimals + 1, "0");
  if (decimals === 0) return digits;
  const fraction = digits
    .slice(-decimals)
    .slice(0, maxFractionDigits)
    .replace(/0+$/, "");
  return digits.slice(0, -decimals) + (fraction ? `.${fraction}` : "");
}

const min = (a, b) => (a < b ? a : b);
const ceilDivide = (a, b) => (a + b - 1n) / b;

function integerSquareRoot(number) {
  if (number < 2n) return number;
  let root = 1n << BigInt(Math.ceil(number.toString(2).length / 2));
  for (;;) {
    const next = (root + number / root) >> 1n;
    if (next >= root) return root;
    root = next;
  }
}

export function quoteOrder(market, request) {
  const {
    kind,
    amount,
    secondAmount,
    reverse = false,
    slippage = 50,
  } = request;
  const { reserves, tokens, supply } = market;
  if (!Number.isInteger(slippage) || slippage < 0 || slippage > 5000) {
    throw new Error("Set slippage between 0% and 50%.");
  }
  const minimum = (value) =>
    ceilDivide(value * (BASIS_POINTS - BigInt(slippage)), BASIS_POINTS);

  if (kind === "swap") {
    const from = reverse ? "b" : "a";
    const to = reverse ? "a" : "b";
    const input = parseAmount(amount, tokens[from].decimals);
    if (reserves[from] === 0n || reserves[to] === 0n) {
      throw new Error("This pool needs liquidity before you can swap.");
    }
    u64(reserves[from] + input);
    const feeAdjusted = input * 997n;
    const output =
      (reserves[to] * feeAdjusted) / (reserves[from] * 1000n + feeAdjusted);
    if (output === 0n)
      throw new Error("Increase the amount to receive tokens.");
    return { input, output, minimum: minimum(output) };
  }

  if (kind === "deposit") {
    const maxA = parseAmount(amount, tokens.a.decimals);
    const maxB = parseAmount(secondAmount, tokens.b.decimals);
    let a = maxA;
    let b = maxB;
    let lp;
    if (supply === 0n) {
      lp = integerSquareRoot(u64(reserves.a + a) * u64(reserves.b + b));
    } else {
      if (reserves.a === 0n || reserves.b === 0n) {
        throw new Error("The pool reserves are incomplete.");
      }
      lp = min((maxA * supply) / reserves.a, (maxB * supply) / reserves.b);
      if (lp === 0n)
        throw new Error("Increase the amounts to receive LP tokens.");
      a = ceilDivide(lp * reserves.a, supply);
      b = ceilDivide(lp * reserves.b, supply);
    }
    u64(reserves.a + a);
    u64(reserves.b + b);
    u64(supply + lp);
    return { a, b, lp, maxA, maxB, minimum: minimum(lp), output: lp };
  }

  if (kind === "withdraw") {
    const lp = parseAmount(amount, tokens.lp.decimals);
    if (lp > supply) throw new Error("Amount exceeds the pool’s LP supply.");
    const a = (lp * reserves.a) / supply;
    const b = (lp * reserves.b) / supply;
    if (a === 0n && b === 0n) {
      throw new Error("Increase the amount to receive tokens.");
    }
    return { a, b, lp, minimumA: minimum(a), minimumB: minimum(b) };
  }

  throw new Error("Unknown pool action.");
}

function changesFor({ kind, reverse }, quote) {
  if (kind === "swap") {
    return reverse
      ? { a: quote.output, b: -quote.input, lp: 0n }
      : { a: -quote.input, b: quote.output, lp: 0n };
  }

  return kind === "deposit"
    ? { a: -quote.a, b: -quote.b, lp: quote.lp }
    : { a: quote.a, b: quote.b, lp: -quote.lp };
}

function checkBalances(market, changes) {
  if (!market.balances) throw new Error("Connect your wallet to continue.");
  for (const key of Object.keys(changes)) {
    if (market.balances[key] + changes[key] < 0n) {
      throw new Error(`Insufficient ${market.tokens[key].symbol} balance.`);
    }
  }
}

export function createMarket() {
  let state = demo();
  let live = null;
  let pending = false;
  const listeners = new Set();

  function update(next) {
    state = next;
    for (const listener of listeners) listener();
  }

  async function run(work) {
    if (pending) throw new Error("Wait for the current action to finish.");
    pending = true;
    try {
      return await work();
    } finally {
      pending = false;
    }
  }

  async function open(options, shouldConnect) {
    return run(async () => {
      const { openPool } = await import("./solana.js");
      const next = await openPool(options, shouldConnect);
      live?.close();
      live = next;
      update(next.state);
      next.watch((current) => {
        if (live === next) update(current);
      });
    });
  }

  return {
    snapshot: () => state,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    quote: (request) => quoteOrder(state, request),
    load: (options) => open(options, false),
    connect: (options) => open(options, true),
    reset() {
      if (pending) throw new Error("Wait for the current action to finish.");
      live?.close();
      live = null;
      update(demo());
    },
    execute(request) {
      return run(async () => {
        const quote = quoteOrder(state, request);
        const changes = changesFor(request, quote);
        checkBalances(state, changes);
        if (live) {
          const receipt = await live.execute(request, quote);
          if (receipt.state) update(receipt.state);
          return { signature: receipt.signature };
        }

        update({
          ...state,
          reserves: {
            a: state.reserves.a - changes.a,
            b: state.reserves.b - changes.b,
          },
          supply: state.supply + changes.lp,
          balances: {
            a: state.balances.a + changes.a,
            b: state.balances.b + changes.b,
            lp: state.balances.lp + changes.lp,
          },
        });
        return { signature: null };
      });
    },
  };
}
