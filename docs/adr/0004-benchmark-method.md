# 4. Benchmark method, and making the cost follow what is kept

Status: accepted, 2026-12-01

## Context

The headline metric is time per fit at 1k messages and the speed-up over a pure-Python
equivalent. A speed-up is only honest if the baseline runs the same algorithm and gives the
same output.

## Decision

- `bench/reference.py` is a line-by-line Python port of the core. It is tested against every
  shared vector and, with Hypothesis, against the binding on random conversations: same
  messages, same report.
- `bench/run.py` builds a deterministic 1,000-message conversation, fits it to 25% of its
  size, and times the Rust core alone (`examples/bench.rs`), the Python binding, and the
  baseline: 5 warm-up runs, 30 measured runs, monotonic clocks, p50 and p95, raw samples
  committed in `bench/results/bench.json`.
- A fake summariser with a fixed 5 ms delay measures the summarise path's own overhead.
- Truncation searches gallop (1, 2, 4, ... then bisect) instead of bisecting the whole range,
  and each message is counted once. The cost of a cut then grows with what is kept, which is
  small when the budget is tight. The baseline uses the same search so the comparison stays
  like for like.

## Consequences

- The table states the machine, commit and date; CI re-runs the benchmark and uploads it but
  does not overwrite the committed numbers, since CI machines vary.
