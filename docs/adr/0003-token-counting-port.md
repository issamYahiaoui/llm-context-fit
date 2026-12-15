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

- Counts for non-OpenAI models are approximate with the built-in counters; the README says so
  and suggests a margin, or a counter of the user's own.
- Python and Node can pass their own counter function. The bindings wrap it in
  an adapter of the same port and call `fit_json_with_counter` (Node) or
  `fit_value_with_counter` (Python). Because those callables must
  stay on the caller's thread, `TokenCounter` no longer requires `Send + Sync`;
  `counter_by_name` still returns a thread-safe counter. A failing callback is kept and
  re-raised as `counter_failed` once the fit returns; until then the adapter returns 0, so
  the core needs no error path in its hot loop.

## Addendum, 2026-12-15: stop counting at the limit

Most counting during a cut answers a yes-or-no question: does this candidate fit in its
target? A full count of a candidate that is far over the target is wasted work.

- The port gains `count_within(text, limit) -> Option<usize>`: the count when the text has at
  most `limit` tokens, `None` otherwise. Its default calls `count`, so custom counters from
  Python and Node keep working unchanged.
- The tiktoken adapter overrides it with `bpe-openai`'s `count_till_limit`, which stops
  encoding once the limit is passed. A property test checks it against `tiktoken-rs` at, just
  above and just below the true count of every random string.
- The fit checks use it: the compacted-JSON check, each probe of the galloping search over
  array and object prefixes, and each text cut candidate. When text fits, the count returned is
  exact, so the output and the report are unchanged on every shared vector.
- Measured on the benchmark input (1k messages, budget 25% of its o200k size), callgrind
  instructions for the cutting phase (a fit with cuts minus a fit with no cuts) fell from
  210.7 M to 111.8 M (-47%). `make bench` p50 for the Rust core with o200k went from 25.0 ms
  to 20.0 ms; the character estimate is unaffected, since counting it is already cheap.
