# Backlog

Ranked; the top unchecked item is next. One item per session, delivered with tests and docs,
then ticked. New ideas go at the bottom.

- [x] **Proportional tool-result truncation strategy.** Oldest-first cutting can turn an old
  result into a stub while newer ones stay whole; a `truncate_tool_results_evenly` strategy
  shares the cut across results by size.
  *Check:* a new strategy variant in Rust, Python and Node; a shared vector where three
  results are each cut to within 10% of the same share; property tests still pass.
- [ ] **Custom token counter from Python and Node.** Users of Anthropic or Gemini models want
  their own counts.
  *Check:* `fit(..., counter=callable)` in both bindings; a test where a counter that returns
  `len(text)` gives the same output as an equivalent Rust counter.
- [ ] **Anthropic message format.** Content-part arrays and `tool_use` / `tool_result` blocks
  are kept whole today; cutting inside `tool_result` text and grouping `tool_use` with its
  result makes Tailor useful with the Anthropic API.
  *Check:* shared vectors in Anthropic format covering a cut `tool_result` and a dropped
  `tool_use` pair; property tests extended to that format.
- [ ] **Native object conversion in the bindings.** JSON in and out costs about as much as the
  fit from Python; converting with `pythonize` and napi `serde-json` may halve it.
  *Check:* `make bench` shows a lower p50 for the Python binding; keep the change only if it
  does, and record the before and after in ADR 1.
- [ ] **Publish wheels and npm prebuilds from CI.** Today users build from source. Build
  manylinux, macOS and Windows artifacts on release (publishing stays disabled while the repo
  is private).
  *Check:* the release workflow attaches wheels and `.node` files for three platforms to the
  GitHub release; a job installs each wheel and runs one test.
- [ ] **`keep_last_n` and `keep_first_n` policy fields.** Common requests: always keep the
  last N turns, or the first user message that set the task.
  *Check:* fields in all three languages, documented in the README table, a vector for each.
- [ ] **Middle-out text truncation.** For logs the end matters as much as the start; an option
  to keep the head and tail of a text result with the note in the middle.
  *Check:* `text_mode: "head" | "head_tail"` policy field; a vector where a build log keeps its
  last error line.
- [ ] **Async summariser.** Python `async def` and Node promises for the summariser, so it can
  call a model without blocking.
  *Check:* `fit_async` in Python and `fitAsync` in Node with tests using a fake async
  summariser with a fixed delay; the benchmark gains an async row.
- [ ] **Token-limit-aware counting.** `bpe-openai` can stop counting once a limit is passed;
  using it in the "does this fit" checks avoids counting text that is already over.
  *Check:* `make bench` o200k p50 drops; vectors unchanged.
- [ ] **Smaller binaries.** The CLI and the Node addon are about 48 MiB, mostly `bpe-openai`'s
  prebuilt tables. A `chars`-only build feature, or loading only the requested encoding,
  would cut that for users who do not need exact counts.
  *Check:* a documented cargo feature or loader; the "Build size" row in the README drops;
  the tokenizer parity test still passes.
- [ ] **WebAssembly build for the browser and Workers.** The core has no I/O, so it can run in
  a browser playground on the live site.
  *Check:* a `wasm32-unknown-unknown` build in CI, a page on the site that fits a pasted
  conversation, and the shared vectors passing under Node through the WASM build.
