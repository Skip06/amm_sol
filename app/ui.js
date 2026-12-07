import { createMarket, formatAmount } from "./market.js";

const market = createMarket();
const $ = (id) => document.getElementById(id);
const amount = $("first-amount");
const secondAmount = $("second-amount");
const marketForm = $("market-form");
const connectionForm = $("connection-form");
const settingsForm = $("settings-form");
const network = $("network");
const poolAddress = $("pool-address");
const tradeButton = $("trade-button");
const modeLabels = {
  demo: "Demo mode",
  devnet: "Solana devnet",
  localnet: "Local validator",
};
const actionLabels = {
  swap: "Swap",
  deposit: "Add liquidity",
  withdraw: "Remove liquidity",
};

let kind = "swap";
let reverse = false;
let slippage = 50;
let trading = false;
let connecting = false;

function feedback(id, message = "") {
  const node = $(id);
  node.hidden = !message;
  node.textContent = message;
}

function number(id, value) {
  const node = $(id);
  if (node.textContent === value) return;
  node.textContent = value;
  node.getAnimations().forEach((animation) => animation.cancel());
  if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
    node.animate(
      [
        { opacity: 0.72, transform: "translateY(3px)" },
        { opacity: 1, transform: "translateY(0)" },
      ],
      { duration: 220, easing: "cubic-bezier(.19,.72,.21,1)" }
    );
  }
}

function tokenMark(symbol) {
  const mark = $("token-mark").content.firstElementChild.cloneNode(true);
  mark.dataset.token = symbol;
  const glyph = { SOL: "sol", USDC: "usdc", LP: "current" }[symbol];
  if (glyph) mark.querySelector("use").setAttribute("href", `#i-${glyph}`);
  else mark.textContent = symbol.replace(/^Token /, "").slice(0, 2);
  return mark;
}

function tokenChip(id, token) {
  const chip = $(id);
  if (chip.dataset.symbol !== token.symbol) {
    chip.dataset.symbol = token.symbol;
    chip.replaceChildren(
      tokenMark(token.symbol),
      document.createTextNode(token.symbol)
    );
  }
  chip.title = token.address ?? token.symbol;
}

function value(value, token, places = token.decimals) {
  return formatAmount(value, token.decimals, places);
}

function quantity(amount, token, places) {
  return `${value(amount, token, places)} ${token.symbol}`;
}

function grouped(value) {
  const [whole, fraction] = value.split(".");
  return [whole.replace(/\B(?=(\d{3})+(?!\d))/g, ","), fraction]
    .filter(Boolean)
    .join(".");
}

function request() {
  return {
    kind,
    reverse,
    slippage,
    amount: amount.value,
    secondAmount: secondAmount.value,
  };
}

function keys() {
  if (kind === "withdraw") return ["lp", "a"];
  if (kind === "swap" && reverse) return ["b", "a"];
  return ["a", "b"];
}

function updateForm() {
  const { tokens, balances, mode } = market.snapshot();
  const [first, second] = keys();
  const deposit = kind === "deposit";
  const withdraw = kind === "withdraw";
  const swap = kind === "swap";
  $("workbench-title").textContent = actionLabels[kind];
  $("liquidity-modes").hidden = swap;
  $("deposit-mode").checked = deposit;
  $("withdraw-mode").checked = withdraw;
  $("first-label").textContent = swap
    ? "You pay"
    : withdraw
    ? "LP tokens to burn"
    : "First token maximum";
  $("second-label").hidden = !deposit;
  $("second-output-label").hidden = deposit;
  $("second-output").hidden = deposit;
  secondAmount.hidden = !deposit;
  $("reverse").hidden = !swap;
  $("reverse").toggleAttribute("data-reverse", reverse);
  tokenChip("first-token", tokens[first]);
  tokenChip("second-token", tokens[second]);

  const firstBalance = balances?.[first];
  const secondBalance = balances?.[second];
  $("first-balance").textContent =
    firstBalance === undefined
      ? "Connect wallet to see balance"
      : `Balance: ${value(firstBalance, tokens[first])}`;
  $("first-max").hidden = firstBalance === undefined || firstBalance === 0n;
  $("second-max").hidden =
    !deposit || secondBalance === undefined || secondBalance === 0n;
  amount.disabled = trading;
  secondAmount.disabled = trading;
  $("first-max").disabled = trading;
  $("second-max").disabled = trading;
  $("reverse").disabled = trading;
  $("deposit-mode").disabled = trading;
  $("withdraw-mode").disabled = trading;

  let quote = null;
  let quoteError = "";
  if (amount.value.trim() && (!deposit || secondAmount.value.trim())) {
    try {
      quote = market.quote(request());
      if (
        balances &&
        (swap ? quote.input : withdraw ? quote.lp : quote.a) > balances[first]
      ) {
        quoteError = `Insufficient ${tokens[first].symbol} balance.`;
      } else if (balances && deposit && quote.b > balances[second]) {
        quoteError = `Insufficient ${tokens[second].symbol} balance.`;
      }
    } catch (error) {
      quoteError = error.message;
    }
  }

  const estimated = quote ? (withdraw ? quote.a : quote.output) : null;
  const outputText =
    estimated === null || deposit ? "0" : value(estimated, tokens[second]);
  number("second-output", outputText);
  $("second-output").toggleAttribute("data-empty", estimated === null);
  $("second-balance").textContent =
    withdraw && quote
      ? `Also receive ${quantity(quote.b, tokens.b)}`
      : secondBalance === undefined
      ? ""
      : `Balance: ${value(secondBalance, tokens[second])}`;

  const percent = `${slippage / 100}% slippage`;
  if (quote && swap) {
    const price =
      Number(value(quote.output, tokens[second])) /
      Number(value(quote.input, tokens[first]));
    $("quote-primary").textContent = `1 ${
      tokens[first].symbol
    } ≈ ${new Intl.NumberFormat("en", { maximumSignificantDigits: 7 }).format(
      price
    )} ${tokens[second].symbol}`;
    $("quote-secondary").textContent = `Min. ${quantity(
      quote.minimum,
      tokens[second]
    )}`;
  } else if (quote && deposit) {
    $("quote-primary").textContent = `Deposit ${quantity(
      quote.a,
      tokens.a
    )} + ${quantity(quote.b, tokens.b)}`;
    $("quote-secondary").textContent = `Min. ${quantity(
      quote.minimum,
      tokens.lp
    )}`;
  } else if (quote && withdraw) {
    $("quote-primary").textContent = `Min. ${quantity(
      quote.minimumA,
      tokens.a
    )} + ${quantity(quote.minimumB, tokens.b)}`;
    $("quote-secondary").textContent = percent;
  } else {
    $("quote-primary").textContent = swap ? "0.30% pool fee" : "";
    $("quote-secondary").textContent = percent;
  }

  feedback("form-error", quoteError);
  const walletNeeded = !balances && mode !== "demo";
  tradeButton.disabled =
    trading || (!walletNeeded && (!quote || Boolean(quoteError)));
  $("trade-label").textContent = trading
    ? "Confirming…"
    : walletNeeded
    ? "Connect wallet"
    : !quote
    ? deposit
      ? "Enter both amounts"
      : "Enter an amount"
    : mode === "demo"
    ? swap
      ? "Swap in demo"
      : `${actionLabels[kind]} in demo`
    : actionLabels[kind];

  return quote && !quoteError;
}

function updateMarket() {
  const { mode, tokens, reserves, account, address } = market.snapshot();
  $("mode-label").textContent = modeLabels[mode];
  $("mode-button").toggleAttribute("data-live", mode !== "demo");
  $("wallet-label").textContent = account
    ? `${account.slice(0, 4)}…${account.slice(-4)}`
    : "Connect wallet";
  $("wallet-button").setAttribute(
    "aria-label",
    account ? `Connected wallet ${account}` : "Connect wallet"
  );
  $("pool-name").textContent = `${tokens.a.symbol} / ${tokens.b.symbol}`;
  const pair = $("pool-token-pair");
  if (pair.dataset.symbols !== `${tokens.a.symbol}/${tokens.b.symbol}`) {
    pair.dataset.symbols = `${tokens.a.symbol}/${tokens.b.symbol}`;
    pair.replaceChildren(
      tokenMark(tokens.a.symbol),
      tokenMark(tokens.b.symbol)
    );
  }
  $("reserve-a-title").textContent = `${tokens.a.symbol} reserves`;
  $("reserve-b-title").textContent = `${tokens.b.symbol} reserves`;
  number("reserve-a", grouped(value(reserves.a, tokens.a, 6)));
  number("reserve-b", grouped(value(reserves.b, tokens.b, 6)));
  $("mint-details").hidden = !address;
  $("active-pool-address").textContent = address ?? "";
  $("mint-a-address").textContent = tokens.a.address ?? "";
  $("mint-b-address").textContent = tokens.b.address ?? "";
  $("mint-lp-address").textContent = tokens.lp.address ?? "";
  updateForm();
}

function clearFeedback() {
  feedback("form-status");
  $("form-status").removeAttribute("data-pending");
  $("transaction-link").hidden = true;
}

function clearAmounts() {
  amount.value = "";
  secondAmount.value = "";
}

function route() {
  const liquidity = location.hash === "#liquidity";
  const next = liquidity
    ? $("withdraw-mode").checked
      ? "withdraw"
      : "deposit"
    : "swap";
  if (kind !== next) {
    clearAmounts();
    clearFeedback();
    kind = next;
  }
  for (const link of document.querySelectorAll("[data-route]")) {
    if ((link.dataset.route === "liquidity") === liquidity)
      link.setAttribute("aria-current", "page");
    else link.removeAttribute("aria-current");
  }
  $("title-first").textContent = liquidity ? "Fund a pool." : "Swap tokens.";
  $("title-second").textContent = liquidity ? "Own a share" : "Set your terms";
  $("page-description").replaceChildren(
    document.createTextNode(
      liquidity
        ? "Deposit tokens to earn a share of the pool."
        : "Trade directly from a Solana liquidity pool."
    ),
    document.createTextNode(" "),
    Object.assign(document.createElement("br"), { className: "desktop-break" }),
    document.createTextNode(
      liquidity
        ? "Burn your LP tokens to withdraw your share."
        : "See your rate and minimum output before you swap."
    )
  );
  updateForm();
}

function showDialog(id, trigger = "") {
  if (trading || connecting) return;
  if (id === "connection") {
    const { mode, address } = market.snapshot();
    network.value =
      mode === "demo" && trigger === "wallet-button" ? "devnet" : mode;
    poolAddress.value = address ?? "";
    feedback("connection-message");
    updateConnection();
  } else {
    $("slippage-value").value = String(slippage / 100);
    updatePreset();
    feedback("settings-message");
  }
  $(`${id}-dialog`).showModal();
}

function updateConnection() {
  const demo = network.value === "demo";
  $("pool-address-field").hidden = demo;
  $("load-pool").hidden = demo;
  $("connect-wallet").textContent = connecting
    ? "Connecting…"
    : demo
    ? "Use demo pool"
    : "Connect wallet";
  $("connect-wallet").disabled = connecting;
  $("load-pool").disabled = connecting;
  network.disabled = connecting;
  poolAddress.disabled = connecting;
}

async function connectionAction(connect) {
  if (connecting || trading) return;
  const mode = network.value;
  const address = poolAddress.value.trim();
  if (mode !== "demo" && !address) {
    feedback("connection-message", "Enter a Solana pool address.");
    poolAddress.focus();
    return;
  }
  connecting = true;
  feedback("connection-message");
  updateConnection();
  const before = market.snapshot();
  try {
    if (mode === "demo") {
      if (before.mode !== "demo") market.reset();
    } else if (connect) await market.connect({ mode, address });
    else await market.load({ mode, address });
    if (before.address !== address || before.mode !== mode) {
      clearAmounts();
      clearFeedback();
    }
    updateForm();
    $("connection-dialog").close();
  } catch (error) {
    feedback("connection-message", error.message);
  } finally {
    connecting = false;
    updateConnection();
  }
}

function updatePreset() {
  const custom = $("slippage-value").value;
  for (const preset of settingsForm.elements.preset) {
    preset.checked = preset.value === custom;
  }
}

for (const button of document.querySelectorAll("[data-dialog]")) {
  button.addEventListener("click", () =>
    showDialog(button.dataset.dialog, button.id)
  );
}
for (const button of document.querySelectorAll("[data-close]")) {
  button.addEventListener("click", () => {
    if (!connecting) button.closest("dialog").close();
  });
}
$("connection-dialog").addEventListener("cancel", (event) => {
  if (connecting) event.preventDefault();
});
for (const dialog of document.querySelectorAll("dialog")) {
  dialog.addEventListener("click", (event) => {
    if (event.target !== dialog || connecting) return;
    const rect = dialog.getBoundingClientRect();
    if (
      event.clientX < rect.left ||
      event.clientX > rect.right ||
      event.clientY < rect.top ||
      event.clientY > rect.bottom
    )
      dialog.close();
  });
}

network.addEventListener("change", () => {
  const { mode, address } = market.snapshot();
  if (network.value === mode && address) poolAddress.value = address;
  feedback("connection-message");
  updateConnection();
});
poolAddress.addEventListener("input", () => feedback("connection-message"));
connectionForm.addEventListener("submit", (event) => {
  event.preventDefault();
  void connectionAction(true);
});
$("load-pool").addEventListener("click", () => void connectionAction(false));
settingsForm.addEventListener("change", (event) => {
  if (event.target.name === "preset") {
    $("slippage-value").value = event.target.value;
    feedback("settings-message");
  }
});
$("slippage-value").addEventListener("input", () => {
  updatePreset();
  feedback("settings-message");
});
settingsForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const raw = $("slippage-value").value.trim();
  const percent = Number(raw);
  if (!/^(?:\d+(?:\.\d{0,2})?|\.\d{1,2})$/.test(raw) || percent > 50) {
    feedback(
      "settings-message",
      "Enter a percentage from 0 to 50 with up to two decimal places."
    );
    $("slippage-value").focus();
    return;
  }
  slippage = Math.round(percent * 100);
  $("settings-dialog").close();
  clearFeedback();
  updateForm();
});

for (const field of [amount, secondAmount]) {
  field.addEventListener("input", () => {
    clearFeedback();
    updateForm();
  });
}
for (const [position, field] of [
  [0, amount],
  [1, secondAmount],
]) {
  $(position ? "second-max" : "first-max").addEventListener("click", () => {
    const key = keys()[position];
    const { balances, tokens } = market.snapshot();
    if (!balances) return;
    field.value = value(balances[key], tokens[key]);
    field.focus();
    clearFeedback();
    updateForm();
  });
}
$("reverse").addEventListener("click", () => {
  const quoted = $("second-output").hasAttribute("data-empty")
    ? ""
    : $("second-output").textContent;
  reverse = !reverse;
  if (quoted) amount.value = quoted;
  clearFeedback();
  updateForm();
});

$("liquidity-modes").addEventListener("change", route);
window.addEventListener("hashchange", route);
marketForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  if (trading || connecting) return;
  const { mode, balances } = market.snapshot();
  if (!balances) {
    showDialog("connection", "wallet-button");
    return;
  }
  if (!updateForm()) return;
  const order = request();
  const action = actionLabels[order.kind];
  clearFeedback();
  trading = true;
  feedback(
    "form-status",
    mode === "demo"
      ? "Updating demo balances…"
      : "Waiting for wallet approval and confirmation…"
  );
  $("form-status").setAttribute("data-pending", "");
  updateForm();

  let errorMessage = "";
  try {
    const { signature } = await market.execute(order);
    clearAmounts();
    const result = {
      swap: "Swap complete.",
      deposit: "Liquidity added.",
      withdraw: "Liquidity removed.",
    }[order.kind];
    feedback(
      "form-status",
      mode === "demo" ? `${result} Demo balances updated.` : result
    );
    if (signature && mode === "devnet") {
      $(
        "transaction-link"
      ).href = `https://explorer.solana.com/tx/${encodeURIComponent(
        signature
      )}?cluster=devnet`;
      $("transaction-link").hidden = false;
    }
    if (signature && mode === "localnet")
      feedback("form-status", `${result} Transaction: ${signature}`);
  } catch (error) {
    errorMessage = error.message || `${action} failed. Try again.`;
    feedback("form-status");
  } finally {
    trading = false;
    $("form-status").removeAttribute("data-pending");
    updateMarket();
    if (errorMessage) feedback("form-error", errorMessage);
  }
});

market.subscribe(updateMarket);
route();
updateMarket();
