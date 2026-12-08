# 1. One Rust core, two thin bindings, JSON at the boundary

Status: accepted, 2026-12-01

## Context

The goal is one fast core shared by Python and Node, with the same test vectors passing
through all three. Chat messages are open-ended: providers add fields (`cache_control`,
`refusal`, `audio`) that must survive untouched.

## Decision

- `tailor-core` (Rust) holds all logic, in ports-and-adapters layers: `domain` (messages,
  policy, truncation, report; pure), `ports` (`TokenCounter`, `Summarizer`), `application`
  (`fit`), `adapters` (token counters). The CLI is a thin transport over `fit`.
- Bindings are PyO3 (maturin, abi3 for Python 3.12+) and napi-rs v3. Each exposes one fit
  function, implemented once in the core: `fit_json` for JSON text, `fit_value_with_counter`
  for parsed `serde_json::Value`s.
- Messages cross the Node boundary as JSON text, and the Python boundary as Python objects
  (see "Native objects in Python" below). Unknown fields go through `serde(flatten)`, and
  `serde_json` runs with `preserve_order` and `arbitrary_precision`, so field order and
  number literals survive a round trip exactly.
- Validation at each edge uses the language's standard: Pydantic v2 in Python, Zod in
  TypeScript, serde in Rust (unknown policy fields are rejected everywhere).

## Consequences

- One implementation of the algorithm; the bindings only validate, convert and map errors.
- The summariser is a callback into the host language, called synchronously at most once.
  Its exception is re-raised as the cause (Python) or kept as `cause` (Node).

## Native objects in Python (2026-12-08)

JSON text in and out was a large share of a call from Python: `json.dumps`, a parse in Rust,
and the reverse for the result. The Python binding now walks the Python objects into a
`serde_json::Value` and builds the result dicts directly (`bindings/python/src/convert.rs`).

- **Not `pythonize`.** With `arbitrary_precision`, `serde_json` serialises a number as a
  private one-field struct, which `pythonize` would hand to Python as a dict. A 150-line
  converter keeps exact control instead.
- **Same output as the JSON path.** A float goes through its `repr`, which is what
  `json.dumps` writes, so token counts match to the character; a number with a fraction or
  exponent comes back as `float`, any other as `int` of any size. Keys and accepted types
  follow `json.dumps`; NaN, infinity, sets, bytes and cycles raise `InvalidInputError`.
- **One fallback.** serde's buffer for flattened fields cannot hold an integer between 2^64
  and 2^128, so a value that fails the direct read is parsed again from JSON text. That path
  gives the same result and errors as before.

Measured at 1k messages, budget 25%, on an Intel Xeon @ 2.10GHz shared VM, before (`36b004f`)
and after (`735d070`):

| Measure | Before | After |
|---|---|---|
| Instructions per fit, chars counter (cachegrind) | 138.4 M | 104.5 M (-24%) |
| Instructions per fit, o200k counter (cachegrind) | 535.4 M | 500.7 M (-6.5%) |
| CPU time of a fit with nothing to cut, chars (300 runs, p50) | 6.6 ms | 2.8 ms |
| `make bench`, Python binding chars, p50 / p95 | 13.5 / 19.0 ms | 10.3 / 10.8 ms |
| `make bench`, Python binding o200k, p50 / p95 | 61.2 / 84.9 ms | 40.6 / 55.5 ms |

Wall-clock time on that machine varies by up to half between runs: the pure-Rust rows,
unchanged code, moved by 11% and 51% between the two `make bench` runs, and two other
runs after the change gave 13.9 and 16.0 ms for the chars row. The instruction counts
(`valgrind --tool=cachegrind --cache-sim=no`, 4 fits minus 0) are the stable figure, and
they favour the change, so it stays.

Node keeps JSON text. There `JSON.stringify` and `JSON.parse` take about 1.6 ms of a 15.8 ms
call, so there is little to win, and napi's `serde-json` converter differs from
`JSON.stringify`: it rejects `undefined` fields instead of dropping them, ignores `toJSON`,
and writes integers above 2^32 as floats, which would change output and counts.
