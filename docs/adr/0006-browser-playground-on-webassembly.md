# 6. A browser playground that runs the core as WebAssembly

Status: accepted, 2026-12-03

## Context

Trying Tailor meant cloning the repo and building Rust, Python or Node. A visitor should be
able to paste a conversation, move a budget and see what is kept, cut or dropped, in a few
seconds and with nothing installed. The page must run the real algorithm, not a port of it
that could drift, and it must not send what the visitor types anywhere.

## Decision

- A fourth binding, `bindings/wasm` (`llm-context-fit-wasm`), compiles `tailor-core` to
  `wasm32-unknown-unknown` with `wasm-bindgen` (`--target web`). It exposes the same JSON
  boundary as the other bindings: `fitJson`, `countTokens` and `counterNames`. Errors keep
  the stable `kind: message` form the Node binding uses.
- It builds without the `tiktoken` feature. With the o200k and cl100k tables the module is
  about 49 MB, too large for a page that should be usable in seconds and over the Workers
  per-file asset limit; with the character estimate it is about 270 KB. The page says which
  counter it uses.
- No summariser: the playground spends no tokens. Its strategies are the structural cuts and
  `drop_oldest`.
- The playground is a page of the existing static site (`/playground/`), deployed by the same
  release job. There is no server code: nothing typed leaves the browser, and nothing is
  stored except the theme choice.
- Playwright drives the built site in CI (`make playground-test`), and the deploy job runs the
  same tests against the live URL after each deploy.

## Consequences

- The playground's counts are estimates (one token per four characters). Exact counts stay in
  the CLI and the Python and Node packages. A smaller exact tokenizer build would lift this.
- The release job needs the `wasm32-unknown-unknown` target and a `wasm-bindgen` CLI pinned
  to the crate's version.

## Update, 2026-12-17: one build for browsers, Workers and Node

- `fitJson` takes two optional JavaScript callbacks after the counter name, a summariser and
  a token counter, with the same contract as the Node package. The playground passes
  neither, so it still spends no tokens.
- `make test-wasm` builds the module with exact o200k counts and runs every shared test
  vector under Node, loading it through `initSync` with a compiled `WebAssembly.Module`, which
  is how a Cloudflare Worker loads it. CI runs it, so the WebAssembly build cannot drift from
  the native bindings.
