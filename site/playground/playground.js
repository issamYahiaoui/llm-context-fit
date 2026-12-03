// The playground: runs Tailor's Rust core (compiled to WebAssembly) on what the visitor
// types. Everything stays in the page; nothing is sent anywhere or stored.
import init, { fitJson } from "./pkg/llm_context_fit_wasm.js";
import { PRESETS } from "./presets.js";

const COUNTER = "chars";
const NO_LIMIT = 4294967295;
const MIN_BUDGET = 20;

const $ = (id) => document.getElementById(id);
const el = {
  presets: $("presets"),
  messages: $("messages"),
  policy: $("policy"),
  range: $("budget-range"),
  budget: $("budget"),
  status: $("status"),
  changes: $("changes"),
  changesWrap: $("changes-wrap"),
  error: $("error"),
  fitted: $("fitted"),
  fittedWrap: $("fitted-wrap"),
  report: $("report"),
  reportWrap: $("report-wrap"),
};

const ERROR_TITLES = {
  invalid_input: "The messages could not be read",
  invalid_policy: "The policy could not be read",
  budget_unreachable: "This budget cannot be reached",
  unknown_counter: "Unknown token counter",
};

/** Splits "kind: message" thrown by the core into a title and the detail. */
function describeError(err) {
  const text = String(err instanceof Error ? err.message : err);
  const match = /^([a-z_]+): (.*)$/s.exec(text);
  const kind = match?.[1];
  if (kind && ERROR_TITLES[kind]) return { title: ERROR_TITLES[kind], detail: match[2] };
  return { title: "Something went wrong", detail: text };
}

function fit(budget) {
  const policy = el.policy.value.trim() === "" ? undefined : el.policy.value;
  return JSON.parse(fitJson(el.messages.value, budget, policy, COUNTER));
}

/** Tokens the conversation needs before any change, or null when it cannot be read. */
function tokensBefore() {
  try {
    return fit(NO_LIMIT).report.tokens_before;
  } catch {
    return null;
  }
}

function setBudget(value, { fromRange = false } = {}) {
  const budget = Math.max(1, Math.round(Number(value) || 0));
  el.budget.value = String(budget);
  if (!fromRange) el.range.value = String(Math.min(budget, Number(el.range.max)));
  return budget;
}

function syncRange() {
  const total = tokensBefore();
  if (total === null) return;
  const budget = Number(el.budget.value);
  el.range.max = String(Math.max(total, budget, MIN_BUDGET + 1));
  el.range.min = String(MIN_BUDGET);
  el.range.value = String(Math.min(budget, Number(el.range.max)));
}

function cell(text, className) {
  const td = document.createElement("td");
  if (className) td.className = className;
  td.textContent = text;
  return td;
}

function stateCell(kind, word) {
  const td = document.createElement("td");
  const span = document.createElement("span");
  span.className = `state ${kind}`;
  span.textContent = word;
  td.append(span);
  return td;
}

function outcome(change) {
  switch (change?.action) {
    case undefined:
      return { kind: "ok", word: "Kept", why: "Fits as it is." };
    case "truncated":
      return {
        kind: "warn",
        word: `Cut: ${change.kept} of ${change.total} ${change.unit}, ${change.tokens_before} to ${change.tokens_after} tokens`,
        why: change.reason,
      };
    case "dropped":
      return { kind: "fail", word: `Dropped, ${change.tokens} tokens`, why: change.reason };
    case "summarized":
      return { kind: "warn", word: "Summarised", why: change.reason };
    default:
      return { kind: "warn", word: change.action, why: change.reason ?? "" };
  }
}

function renderChanges(input, report) {
  const byIndex = new Map();
  for (const change of report.changes) {
    const indices = change.indices ?? [change.index];
    for (const index of indices) byIndex.set(index, change);
  }
  const rows = input.map((message, index) => {
    const tr = document.createElement("tr");
    const { kind, word, why } = outcome(byIndex.get(index));
    tr.append(cell(String(index), "num"), cell(message.role ?? ""), stateCell(kind, word), cell(why, "why"));
    return tr;
  });
  el.changes.replaceChildren(...rows);
}

function renderStatus(kind, title, detail) {
  const state = document.createElement("span");
  state.className = `state ${kind}`;
  state.textContent = title;
  const meta = document.createElement("span");
  meta.className = "meta";
  meta.textContent = detail;
  el.status.replaceChildren(state, meta);
}

/** Shows a value as the shared folding JSON tree, with a copy button for the whole value. */
function showJson(container, value) {
  const slot = document.createElement("pre");
  container.replaceChildren(slot);
  window.ink.json(slot, value);
}

const number = (n) => n.toLocaleString("en-US");

function run() {
  const budget = Number(el.budget.value);
  let result;
  try {
    result = fit(budget);
  } catch (err) {
    const { title, detail } = describeError(err);
    renderStatus("fail", title, `Budget ${number(budget)} tokens`);
    el.error.textContent = detail;
    el.error.hidden = false;
    el.changesWrap.hidden = el.fittedWrap.hidden = el.reportWrap.hidden = true;
    return;
  }
  const { messages, report } = result;
  const changed = report.changes.length;
  renderStatus(
    changed === 0 ? "ok" : "warn",
    changed === 0
      ? `Fits unchanged: ${number(report.tokens_after)} of ${number(budget)} tokens`
      : `Fits: ${number(report.tokens_before)} to ${number(report.tokens_after)} tokens, budget ${number(budget)}`,
    `${report.messages_before} messages in, ${report.messages_after} out, ${changed} ${changed === 1 ? "change" : "changes"}`,
  );
  renderChanges(JSON.parse(el.messages.value), report);
  showJson(el.fitted, messages);
  showJson(el.report, report);
  el.error.hidden = true;
  el.changesWrap.hidden = el.fittedWrap.hidden = el.reportWrap.hidden = false;
}

let pending = 0;
function schedule({ resize = false } = {}) {
  cancelAnimationFrame(pending);
  pending = requestAnimationFrame(() => {
    if (resize) syncRange();
    run();
  });
}

function choose(preset) {
  for (const chip of el.presets.children) {
    chip.setAttribute("aria-pressed", String(chip.dataset.id === preset.id));
  }
  el.messages.value = preset.messages;
  el.policy.value = preset.policy;
  setBudget(preset.budget);
  schedule({ resize: true });
}

function markCustom() {
  for (const chip of el.presets.children) chip.setAttribute("aria-pressed", "false");
}

function wire() {
  for (const preset of PRESETS) {
    const chip = document.createElement("button");
    chip.type = "button";
    chip.className = "chip";
    chip.dataset.id = preset.id;
    chip.textContent = preset.label;
    chip.addEventListener("click", () => choose(preset));
    el.presets.append(chip);
  }
  el.range.addEventListener("input", () => {
    setBudget(el.range.value, { fromRange: true });
    schedule();
  });
  el.budget.addEventListener("input", () => {
    if (el.budget.value === "") return;
    setBudget(el.budget.value);
    schedule();
  });
  for (const field of [el.messages, el.policy]) {
    field.addEventListener("input", () => {
      markCustom();
      schedule({ resize: true });
    });
  }
}

async function main() {
  wire();
  try {
    await init();
  } catch (err) {
    renderStatus("fail", "The WebAssembly core could not load", String(err));
    return;
  }
  choose(PRESETS[0]);
}

main();
