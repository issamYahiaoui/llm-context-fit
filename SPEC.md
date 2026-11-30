# Spec: llm-context-fit

Read `STANDARDS.md` first; it applies to everything here.

## `llm-context-fit` — ✂️ Tailor

**Pitch.** Fit a conversation into a token budget without breaking it: tool results are cut by whole records, stay valid JSON, and say how much was removed.

**Why it exists.** The large project in this space compresses rather than budgets. Nothing
small truncates tool results structurally, and nothing has one fast core shared by Python and
Node. One reviewed codebase hit the cut-mid-JSON bug twice.

**Stack.** Rust core crate, Python bindings (PyO3, maturin), Node bindings (napi-rs).

**Scope.**
- `fit(messages, budget, policy) -> (messages, report)`: pin, drop oldest, truncate tool results, summarise through a callback.
- Structural truncation: arrays cut by whole elements, objects by whole fields, the true total count appended. Plain text cut at sentence boundaries.
- Token counting behind a trait, with a tiktoken-compatible implementation and a character-estimate fallback.
- The report lists every change and why.
- CLI example that fits a recorded conversation and prints the report.

**Out of scope.** Compression models, semantic deduplication, a proxy.

**Acceptance.**
- Property tests: output never exceeds the budget; pinned messages are never dropped; truncated JSON always parses.
- Same test vectors pass through Rust, Python and Node.
- Benchmark against a pure-Python equivalent in the README.

**Milestones**
- [ ] M1 Rust core: message model, budget policies, structural truncation, property tests, CI
- [ ] M2 Token counting trait and implementations; report
- [ ] M3 Python and Node bindings with shared test vectors
- [ ] M4 CLI example, benchmark, README, logo and banner, ADRs
