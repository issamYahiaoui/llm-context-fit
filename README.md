<p align="center">
  <img src="assets/banner-light.svg#gh-light-mode-only" alt="Tailor: fit a conversation into a token budget without breaking it" width="100%">
  <img src="assets/banner-dark.svg#gh-dark-mode-only" alt="Tailor: fit a conversation into a token budget without breaking it" width="100%">
</p>

# ✂️ Tailor

Fit a conversation into a token budget without breaking it: tool results are cut by whole records, stay valid JSON, and say how much was removed.

**[Try it in your browser](https://llm-context-fit.mr-issam-yahiaoui.workers.dev/playground/)**: paste a conversation, move the budget, and see which messages stay or go and why. Nothing to install.

[![CI](https://github.com/issamYahiaoui/llm-context-fit/actions/workflows/ci.yml/badge.svg)](https://github.com/issamYahiaoui/llm-context-fit/actions/workflows/ci.yml)
![Rust · Python 3.12+ · Node 22](https://img.shields.io/badge/Rust%20%C2%B7%20Python%203.12%2B%20%C2%B7%20Node%2022-555)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

<img src="assets/demo.gif" alt="Terminal: tailor fits a 20,573-token agent session into 12,000 tokens. The 120-item search result keeps 34 items, and jq shows it still parses and ends with '[truncated: 86 of 120 items omitted]'." width="100%">

If the GIF does not play, here is the [last frame](assets/demo.png).
**Walkthrough (88 s, captioned):** [docs/walkthrough.mp4](docs/walkthrough.mp4).
**Live site:** [llm-context-fit.mr-issam-yahiaoui.workers.dev](https://llm-context-fit.mr-issam-yahiaoui.workers.dev), with the [playground](https://llm-context-fit.mr-issam-yahiaoui.workers.dev/playground/), deployed by CI on every release.

## Quickstart

```sh
git clone https://github.com/issamYahiaoui/llm-context-fit && cd llm-context-fit
docker compose up    # or: cargo run --release -p tailor-cli -- examples/agent-session.json --budget 12000
```

Prebuilt packages for Linux x64 (glibc 2.17+), macOS arm64 and Windows x64 are attached to
every [release](https://github.com/issamYahiaoui/llm-context-fit/releases): one Python wheel
per platform (any CPython 3.12+) and one npm tarball that carries all three Node addons.
Nothing is published to PyPI or npm yet, so install from the release files:

```sh
gh release download --repo issamYahiaoui/llm-context-fit --pattern '*.whl' --pattern '*.tgz' --dir tailor
pip install tailor/*manylinux*.whl            # or *macosx*.whl, *win_amd64.whl
npm install ./tailor/llm-context-fit-*.tgz     # Node 22+, all three platforms
```

On other platforms, `make python` and `make node` build from source (Rust stable, uv, pnpm).

From code, the same core:

```python
from llm_context_fit import fit, Policy          # make python

result = fit(messages, budget=8000, policy=Policy(tool_result_max_tokens=1500))
result.messages        # fitted OpenAI or Anthropic messages, unknown fields kept
result.report.changes  # Truncated / Summarized / Dropped, each with a reason
```

```ts
import { fit } from "llm-context-fit"; // make node

const { messages, report } = fit(conversation, 8000, { tool_result_max_tokens: 1500 });
```

## Headline number

<!-- HEADLINE:START -->
Fitting a 1,000-message agent conversation to a quarter of its size takes the Rust core **20.2 ms** at p50 with exact o200k counts (5.5 ms with the character estimate). Called from Python it is **4.2× faster** than the same algorithm in pure Python, which produces identical output on every test vector. 30 runs after warm-up on Intel(R) Xeon(R) Processor @ 2.30GHz, commit `d26315d`, 2026-12-15. Reproduce with `make bench`.
<!-- HEADLINE:END -->

## By the numbers

<!-- STATS:START -->
| Metric | Value | How it was measured |
|---|---|---|
| Source lines | Rust 2,485 · Python 249 · TypeScript 265 | `tokei`, code lines only; unit tests in `#[cfg(test)]` count as source |
| Test lines | Rust 672 · Python 470 · TypeScript 385 · JavaScript 82 | `tokei` over the test directories |
| Tests | 214 (Rust 82 · Python 82 · TypeScript 50) | `cargo test -- --list`, `pytest --collect-only`, vitest JSON report; a property test counts once |
| Line coverage | 91.7% (Rust crates) | `cargo llvm-cov`, fixed proptest seed |
| Test suite wall time | 10.2 s | all three suites, release build, commit `fb2b4fd`, 2026-12-17 |
| Direct runtime dependencies | Rust core 4 · Python package 1 · Node package 1 | manifests |
| Build size | CLI 47.8 MiB · Node addon 47.5 MiB | release, stripped, linux x86_64, default features; most of it is the prebuilt o200k and cl100k tables (ADR 3) |
| WebAssembly module | 324 KiB | `make wasm`: chars only, as the playground and a Worker load it |
| Smaller CLI builds | o200k only 33.5 MiB · chars only 1.1 MiB | same build with `--no-default-features --features o200k`, and with `--no-default-features` |
| Fit 1k messages, Rust core | p50 5.5 ms · p95 5.7 ms (chars) · p50 20.2 ms · p95 20.6 ms (o200k) | `make bench`, 30 runs after warm-up, budget 25% of input; Intel(R) Xeon(R) Processor @ 2.30GHz, commit `d26315d`, 2026-12-15 |
| Fit 1k messages, from Python | p50 7.9 ms · p95 8.5 ms (chars) | includes converting messages in and out of the binding |
| Pure-Python equivalent | p50 33.1 ms · p95 36.3 ms (chars) | `bench/reference.py`, same algorithm, same output on every test vector |
| Speed-up over pure Python | 4.2× at p50 | binding vs `bench/reference.py`, both called from Python |
| Summariser overhead | p50 4.3 ms beyond a fake with a fixed 5 ms delay | fit time with the fake minus its delay |
| Async summariser overhead | p50 11.1 ms beyond a fake with a fixed 5 ms delay | `fit_async` time with an `asyncio.sleep` fake minus its delay; two fit passes |

Raw data: [`bench/results/stats.json`](bench/results/stats.json), [`bench/results/bench.json`](bench/results/bench.json).
<!-- STATS:END -->

## How it works

```mermaid
flowchart LR
  IN[messages + budget + policy] --> PIN[pin: system, last user, explicit]
  PIN --> CAP[cap each tool result<br/>if tool_result_max_tokens]
  CAP --> FITS{fits?}
  FITS -- no --> S1[cut tool results<br/>oldest first, structurally]
  S1 --> S2[summarise oldest run<br/>via your callback]
  S2 --> S3[drop oldest groups<br/>tool calls with their results]
  S3 --> FITS
  FITS -- yes --> OUT[messages + report]
  S3 -. pinned alone over budget .-> ERR[budget_unreachable]
```

- **Structural truncation.** A JSON array keeps a prefix of whole elements and ends with
  `"[truncated: 86 of 120 items omitted]"`. An object keeps whole fields and gains
  `"_truncated": "3 of 7 fields omitted"`. The element at the cut can itself be cut the same
  way. Plain text is cut at a sentence end, then a word, then a character.
- **Groups.** An assistant message with `tool_calls` and its `tool` results are kept or
  dropped together, so the provider never sees an orphaned call or result. The same holds for
  Anthropic `tool_use` blocks and the `tool_result` message after them.
- **Counting.** `o200k` and `cl100k` give exact tiktoken counts; `chars` estimates one token
  per four characters. Per-message overhead follows OpenAI's formula (3 per message, 3 per
  reply). For any other model, pass your own counter (below).
- **The report** lists every truncation, summary and drop with the input index, tokens before
  and after, what was kept out of how many, and the reason. A cut inside an Anthropic
  `tool_result` also names its `block` (and `part`, for a list of content parts).

| Policy field | Default | Meaning |
|---|---|---|
| `pin_system` | `true` | Never touch `system` or `developer` messages |
| `pin_last_user` | `true` | Never touch the last `user` message |
| `pin` | `[]` | More indices to pin (or set `"pinned": true` on a message) |
| `keep_first_n` | `0` | Never touch the first N messages, not counting `system` and `developer` |
| `keep_last_n` | `0` | Never touch the last N messages, not counting `system` and `developer` |
| `tool_result_max_tokens` | none | Cut every tool result to this, even under budget |
| `min_tool_result_tokens` | `32` | Below this, drop instead of cut |
| `text_mode` | `head` | `head_tail` keeps the start and the end of a plain-text tool result |
| `summary_max_tokens` | `256` | Size limit passed to your summariser |
| `summary_role` | `system` | Role of the summary message |
| `strategies` | `truncate_tool_results`, `summarize`, `drop_oldest` | Which to run, in order |

`keep_first_n: 1` keeps the user message that set the task; `keep_last_n: 4` keeps the
latest exchange. A kept tool call keeps all its results, and a kept result keeps its call and
the results beside it, so more than N messages can be kept. Pinned messages count against the
budget: if they alone exceed it, `fit` reports the budget as unreachable.

`text_mode: "head_tail"` is for logs and command output, where the last lines carry the
error: a plain-text tool result keeps its first and last lines (then sentences, words,
characters) in turn, with `[truncated: N of M chars omitted]` on its own line between them.
JSON results are cut by whole records either way.

Strategies: `truncate_tool_results` cuts the oldest tool results first;
`truncate_tool_results_evenly` cuts every tool result by the same share of its size, so no
old result becomes a stub while newer ones stay whole; `summarize` replaces the oldest
unpinned run through your callback; `drop_oldest` removes the oldest unpinned groups.

### Anthropic messages

Messages in the Anthropic Messages API format work as they are; no option is needed. Each
`tool_result` block is cut on its own, by whole records like any other tool result: its string
content, or each `text` part of its content list. Images and other blocks are kept whole. A
message with `tool_use` blocks is dropped together with the `tool_result` message after it.

```python
messages = [
    {"role": "user", "content": "Find open issues about truncation."},
    {"role": "assistant", "content": [
        {"type": "tool_use", "id": "toolu_1", "name": "search", "input": {"q": "truncation"}},
    ]},
    {"role": "user", "content": [
        {"type": "tool_result", "tool_use_id": "toolu_1", "content": json.dumps(issues)},
    ]},
    {"role": "user", "content": "Which one is oldest?"},
]
result = fit(messages, budget=4000, policy=Policy(summary_role="user"))
result.report.changes[0].block  # 0: the tool_result block that was cut, if one was
```

The system prompt is a separate parameter in that API, so subtract its tokens from the
budget. `pin_last_user` pins the last user message that is not only tool results. Set
`summary_role="user"` when you summarise, because the API has no `system` role in messages.

### Your own token counter

For Anthropic, Gemini or local models, pass a function that counts tokens in a piece of
text. `fit` calls it for every piece it measures and the report names it `custom`.

```python
from transformers import AutoTokenizer

tok = AutoTokenizer.from_pretrained("Qwen/Qwen3-8B")
result = fit(messages, budget=8000, counter=lambda text: len(tok.encode(text)))
```

```ts
const result = fit(conversation, 8000, {}, { counter: (text) => myTokenizer.encode(text).length });
```

The function must be deterministic and return a non-negative integer. If it throws or returns
anything else, `fit` raises `CounterError` in Python and a `TailorError` of kind
`counter_failed` in Node, with your error as the cause. It runs on the calling thread, so a
slow counter makes `fit` slow: cache it if you count the same text often.

### Smaller builds

Most of a build is the two prebuilt tokenizer tables. Each encoding is a Cargo feature, on by
default, so a source build can leave out what it does not count with:

| Build flags | Counters in the build |
|---|---|
| none (default) | `o200k`, `cl100k`, `chars` |
| `--no-default-features --features o200k` | `o200k`, `chars` |
| `--no-default-features` | `chars` only |

```sh
cargo build --release -p tailor-cli --no-default-features --features o200k   # CLI
(cd bindings/python && uv run maturin develop --release --no-default-features --features o200k)
(cd bindings/node && pnpm exec napi build --platform --release --output-dir native --no-default-features)
```

The "By the numbers" table has the measured CLI sizes. Without `o200k`, the CLI counts with
`chars` by default; the bindings still default to `o200k`, so pass `counter="chars"` (Python)
or `{ counter: "chars" }` (Node). Asking for an encoding the build left out fails with
`unknown_counter` and names the feature that adds it. The release packages keep both
encodings.

### An async summariser

When the summariser calls a model, use `fit_async` in Python or `fitAsync` in Node and pass
an `async` function. It is awaited without blocking the event loop.

```python
from llm_context_fit import Policy, Strategy, fit_async

async def summarize(messages: list[dict], max_tokens: int) -> str:
    return await my_model.complete(f"Summarise in {max_tokens} tokens: {messages}")

policy = Policy(strategies=(Strategy.SUMMARIZE, Strategy.DROP_OLDEST), summary_role="user")
result = await fit_async(messages, budget=8000, policy=policy, summarize=summarize)
```

```ts
import { fitAsync } from "llm-context-fit";

const { messages, report } = await fitAsync(conversation, 8000, { strategies: ["summarize", "drop_oldest"] }, {
  summarize: async (messages, maxTokens) => myModel.complete(messages, maxTokens),
});
```

The output is the same as `fit` with a summariser that returns the same text. When the
policy reaches the summarise step, the fit runs once to find what to summarise, awaits your
function, and runs again with its text, so a summary costs one more fit of a few
milliseconds (the "Async summariser overhead" row above). A summariser that raises, rejects or
returns anything but a string fails as `SummarizerError` in Python and `summarizer_failed` in
Node, with your error as the cause.

### WebAssembly: browsers, Workers and Node

The core has no I/O, so it also builds for `wasm32-unknown-unknown`. The playground runs this
build, and the same module works in a Cloudflare Worker or under Node. It takes JSON strings,
like the native addon underneath the Node package, and throws errors whose message starts
with the stable kind (`budget_unreachable: ...`).

```sh
make wasm        # chars only, about 330 KB, into target/site-wasm
make test-wasm   # with exact o200k counts; runs the shared test vectors under Node
```

```js
// A Cloudflare Worker: Wrangler imports a .wasm file as a WebAssembly.Module.
import { initSync, fitJson } from "./pkg/llm_context_fit_wasm.js";
import module from "./pkg/llm_context_fit_wasm_bg.wasm";

initSync({ module });
const { messages, report } = JSON.parse(
  fitJson(JSON.stringify(conversation), 8000, JSON.stringify({ keep_last_n: 4 }), "chars"),
);
```

In a browser, call the default export instead: `await init()` fetches the `.wasm` file next
to the script. Two optional arguments follow the counter name: a summariser
`(messagesJson, maxTokens) => string` and a token counter `(text) => number` that replaces
the named one. Both are synchronous; a failure surfaces as `summarizer_failed` or
`counter_failed`. The default build counts with `chars`; add `--features o200k` to the cargo
build for exact counts, at about 34 MB.

## Design decisions and tradeoffs

- **One Rust core, JSON at the boundary** ([ADR 1](docs/adr/0001-rust-core-with-json-boundary.md)).
  Python and Node call the same function; unknown message fields, key order and number
  literals survive exactly. Python hands its dicts to Rust directly, with no JSON text in
  between: a call runs 24% fewer instructions with the chars counter and 6.5% fewer with
  o200k. Node passes JSON text, which V8 writes and reads in about a tenth of a call.
- **Cut whole records, oldest first** ([ADR 2](docs/adr/0002-structural-truncation-and-strategy-order.md)).
  By default older tool results are cut before newer ones, which can leave an old result as a
  stub; the report shows exactly that. `truncate_tool_results_evenly` shares the cut by size
  instead.
- **Exact counts behind a port** ([ADR 3](docs/adr/0003-token-counting-port.md)). `bpe-openai`
  gives tiktoken's counts about twice as fast as `tiktoken-rs`; a differential test keeps them
  equal. Checks of whether a cut fits stop counting once the target is passed. Each encoding
  is a Cargo feature, so a build can leave out the tables it does not need.
- **Measured, like for like** ([ADR 4](docs/adr/0004-benchmark-method.md)). The pure-Python
  baseline is the same algorithm, verified to give the same output.
- **A playground on the same core** ([ADR 6](docs/adr/0006-browser-playground-on-webassembly.md)).
  The browser runs `tailor-core` compiled to WebAssembly, so it cannot drift from the
  library. It counts with the character estimate: the exact tokenizer tables would make the
  page about 49 MB instead of about 330 KB.
- **No telemetry** ([ADR 5](docs/adr/0005-releases-deploy-and-telemetry-scope.md)). Tailor
  makes no calls of its own; your summariser is traced by your SDK.
- **Two message formats, no switch** ([ADR 7](docs/adr/0007-anthropic-message-format.md)).
  OpenAI and Anthropic tool calls and results are recognised by their shape, and each
  Anthropic `tool_result` block is cut on its own.
- **Async summaries in two passes** ([ADR 8](docs/adr/0008-async-summariser-in-two-passes.md)).
  The core stays synchronous with no async runtime; `fit_async` and `fitAsync` run the fit
  up to the summary, await it, and run it again. A summary costs a second fit.

## Compared with

- [LangChain](https://github.com/langchain-ai/langchain)'s `trim_messages` (in `langchain_core.messages`) drops
  whole messages from the start or end to fit a token count. It does not cut inside a tool
  result, so one large result forces a drop. Tailor cuts inside it first and reports what it
  removed. If you already use LangChain and only need message-level trimming, use that.
- [LLMLingua](https://github.com/microsoft/LLMLingua) compresses prompts with a small model.
  It can keep more meaning per token, but needs a model at runtime and does not guarantee
  valid JSON. Tailor is deterministic and has no model.
- Slicing a string to N characters is what most agents do. It is one line, and it breaks
  JSON, which is the bug this project exists for.

## When not to use this

- You need the meaning of everything kept: Tailor cuts and drops; it does not compress
  semantically.
- Your provider is not OpenAI and you have no tokenizer for it: the built-in counts are then
  approximate. Keep a margin, or pass your own counter.
- Your large content is not a tool result (images, long user-pasted parts): only tool results
  are cut; everything else is kept or dropped whole.
- Your budget is so tight that the system prompt and the last question do not fit: `fit`
  raises `budget_unreachable` instead of touching pinned messages.

> [!NOTE]
> Results stay valid JSON, but a cut array ends with a string note. A consumer that expects
> every element to have the same type should handle that last element.

## Contributing

Bug reports and ideas are welcome in [issues](https://github.com/issamYahiaoui/llm-context-fit/issues). Changes per release are in [`CHANGELOG.md`](CHANGELOG.md).

## License

MIT. See [LICENSE](LICENSE).

<!-- SERIES:START -->
## Part of a series

Small, measured pieces of the agent stack. Each works alone and plugs into the next.

| | Repo | What it is |
|---|---|---|
| 📼 Tape | [`llm-replay-proxy`](https://github.com/issamYahiaoui/llm-replay-proxy) | Record real LLM API traffic once, replay it byte for byte in tests, in any language. |
| 🧰 Once | [`tool-once`](https://github.com/issamYahiaoui/tool-once) | Define an agent tool once in TypeScript; use it in every SDK and over MCP. |
| 🤺 Shootout | [`agent-harness-shootout`](https://github.com/issamYahiaoui/agent-harness-shootout) | The same ten agent tasks run through five harnesses, with trajectories, tokens, latency and success side by side. |
| 👣 Trail | [`agent-trajectory-evals`](https://github.com/issamYahiaoui/agent-trajectory-evals) | pytest assertions for what an agent did, not just what it said, with the score change posted on every pull request. |
| 📒 Ledger | [`agent-memory-ledger`](https://github.com/issamYahiaoui/agent-memory-ledger) | A memory service for agents where every write records why it happened and every recall shows its score. |
| 🎧 Callsift | [`callsift`](https://github.com/issamYahiaoui/callsift) | Classify call recordings into a strict QA schema using several engines fused by deterministic rules, with reproducible evals. |
| 🚧 Gatekeeper | [`rag-pr-gate`](https://github.com/issamYahiaoui/rag-pr-gate) | A RAG service where no retrieval change merges without its effect on recall and citation correctness showing up on the pull request. |
| ✍️ Countersign | [`agent-tool-confirm`](https://github.com/issamYahiaoui/agent-tool-confirm) | Human approval for destructive agent tool calls, as a small library: the model cannot change the arguments between preview and execution. |
| ⏱️ Stopwatch | [`voice-latency-bench`](https://github.com/issamYahiaoui/voice-latency-bench) | How much latency does your voice agent framework add, and how do Arabic and English compare? |
| 📞 Caller | [`voice-agent-evals`](https://github.com/issamYahiaoui/voice-agent-evals) | Regression tests for voice agents with pre-recorded callers, so the same call is placed the same way every time. |
| 🔦 Beacon | [`agent-observability-grafana`](https://github.com/issamYahiaoui/agent-observability-grafana) | One Grafana stack for agents built on any SDK: collector rules that normalise each SDK's telemetry to the OpenTelemetry GenAI conventions, and dashboards built only on those names. |
| **✂️ Tailor** | [`llm-context-fit`](https://github.com/issamYahiaoui/llm-context-fit) | Fit a conversation into a token budget without breaking it: tool results are cut by whole records, stay valid JSON, and say how much was removed. |
| 🧹 Thrift | [`prompt-cache-lint`](https://github.com/issamYahiaoui/prompt-cache-lint) | Find what breaks your prompt cache, offline, in CI, and put a price on it. |
| ⚖️ Verdict | [`llm-decide`](https://github.com/issamYahiaoui/llm-decide) | Ask a model a typed question and get probabilities, not prose. |
| 🚪 Open Door | [`ai-crawl-readiness`](https://github.com/issamYahiaoui/ai-crawl-readiness) | Can AI crawlers and answer engines actually read your site? One binary, one score, with evidence. |
| 🧱 Stack | [`agent-stack`](https://github.com/issamYahiaoui/agent-stack) | The whole series running together from one compose file. |
<!-- SERIES:END -->
