# 3. Token counting behind a port, with bpe-openai as the tiktoken adapter

Status: accepted, 2026-12-01

## Context

Budgets are only as good as the counts. Counting is also where the time goes: at 1k messages
the o200k count of every message is most of the cost of `fit`.

## Decision

- `TokenCounter` is a port (`count(&str) -> usize`, `name()`). Adapters: `o200k` and
  `cl100k` (exact tiktoken counts) and `chars` (one token per four characters, no
  dependencies). `counter_by_name` is a small registry of the three.
- The tiktoken-compatible adapter uses GitHub's `bpe-openai`, not `tiktoken-rs`. Both give
  the same counts; `bpe-openai` was about twice as fast on the benchmark input (24 ms against
  44 ms for 960 strings, 580 KB). `tiktoken-rs` stays as a dev-dependency, and a property test
  compares the two on 4,000 random strings per run. The Python test suite also compares with
  the reference `tiktoken` package.
- Message overhead follows OpenAI's published approximation: 3 tokens per message plus role,
  content, name (+1), tool call id and serialised tool calls, and 3 per conversation for the
  reply. The budget applies to that total.

## Consequences

- `bpe-openai` embeds prebuilt tables, so the CLI binary and the Node addon are each about
  48 MiB. That is the price of the faster counts; a lighter build is in the backlog.

- Counts for non-OpenAI models are approximate; the README says so and suggests a margin.
- A custom counter supplied from Python or Node is a backlog item.
