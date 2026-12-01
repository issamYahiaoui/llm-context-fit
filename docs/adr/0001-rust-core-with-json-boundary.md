# 1. One Rust core, two thin bindings, JSON at the boundary

Status: accepted, 2026-12-01

## Context

The spec asks for one fast core shared by Python and Node, with the same test vectors passing
through all three. Chat messages are open-ended: providers add fields (`cache_control`,
`refusal`, `audio`) that must survive untouched.

## Decision

- `tailor-core` (Rust) holds all logic, in ports-and-adapters layers: `domain` (messages,
  policy, truncation, report; pure), `ports` (`TokenCounter`, `Summarizer`), `application`
  (`fit`), `adapters` (token counters). The CLI is a thin transport over `fit`.
- Bindings are PyO3 (maturin, abi3 for Python 3.12+) and napi-rs v3. Each exposes one
  function, `fit_json(messages_json, budget, policy_json, counter, summarize)`, implemented
  once in the core.
- Messages cross the boundary as JSON text. Unknown fields go through `serde(flatten)`, and
  `serde_json` runs with `preserve_order` and `arbitrary_precision`, so field order and
  number literals survive a round trip exactly.
- Validation at each edge uses the language's standard: Pydantic v2 in Python, Zod in
  TypeScript, serde in Rust (unknown policy fields are rejected everywhere).

## Consequences

- One implementation of the algorithm; the bindings only validate, convert JSON and map errors.
- JSON in and out costs about as much as the fit itself from Python (see the benchmark).
  Converting objects natively (`pythonize`, napi `serde-json`) is a backlog item, to be kept
  only if it measures faster.
- The summariser is a callback into the host language, called synchronously at most once.
  Its exception is re-raised as the cause (Python) or kept as `cause` (Node).
