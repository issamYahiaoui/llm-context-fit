"""Benchmark: time per fit at 1k messages, and the speed-up over a pure-Python equivalent.

Rules: a warm-up phase, at least 30 measured runs, a monotonic clock
(`time.perf_counter_ns` in Python, `std::time::Instant` in Rust), p50 and p95, never a
single or best run. A fake summariser with a fixed 5 ms delay, sync and async, separates the
library's own overhead from the provider's. Raw results go to `bench/results/bench.json`.

Run with `make bench`.
"""

import argparse
import asyncio
import json
import platform
import statistics
import subprocess
import tempfile
import time
from collections.abc import Callable
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

import reference
from llm_context_fit import Policy, Strategy, fit, fit_async

ROOT = Path(__file__).resolve().parents[1]
RESULTS = ROOT / "bench" / "results" / "bench.json"
FAKE_DELAY_S = 0.005
BUDGET_SHARE = 0.25


def conversation(n: int) -> list[dict[str, Any]]:
    """`n` messages: user turns, assistant answers and tool calls with large results."""
    out: list[dict[str, Any]] = [{"role": "system", "content": "You are a careful agent."}]
    turn = 0
    while len(out) < n:
        out.append({"role": "user", "content": f"Question {turn}: what changed in batch {turn}?"})
        call_id = f"call_{turn}"
        fn = {"name": "query", "arguments": json.dumps({"batch": turn})}
        out.append(
            {
                "role": "assistant",
                "content": None,
                "tool_calls": [{"id": call_id, "type": "function", "function": fn}],
            }
        )
        if turn % 3 == 2:
            text = " ".join(f"Line {i} of batch {turn} passed in {i * 3} ms." for i in range(60))
            content = text
        else:
            rows = [
                {"id": i, "batch": turn, "name": f"item {i}", "ok": i % 5 != 0} for i in range(40)
            ]
            content = json.dumps(rows)
        out.append({"role": "tool", "tool_call_id": call_id, "content": content})
        out.append({"role": "assistant", "content": f"Batch {turn} has {turn % 7} failures."})
        turn += 1
    return out[:n]


def percentiles(samples_us: list[float]) -> dict[str, float]:
    qs = statistics.quantiles(samples_us, n=100, method="inclusive")
    return {"p50_us": round(qs[49], 1), "p95_us": round(qs[94], 1), "runs": len(samples_us)}


def measure(fn: Callable[[], object], warmup: int, runs: int) -> list[float]:
    for _ in range(warmup):
        fn()
    samples: list[float] = []
    for _ in range(runs):
        start = time.perf_counter_ns()
        fn()
        samples.append((time.perf_counter_ns() - start) / 1000)
    return samples


def rust_core(path: Path, budget: int, counter: str, warmup: int, runs: int) -> list[float]:
    cmd = ["cargo", "run", "-q", "--release", "-p", "tailor-core", "--example", "bench", "--"]
    out = subprocess.run(
        [*cmd, str(path), str(budget), counter, str(warmup), str(runs)],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    )
    return json.loads(out.stdout)["runs"]


def git_commit() -> str:
    out = subprocess.run(
        ["git", "rev-parse", "--short", "HEAD"], cwd=ROOT, capture_output=True, text=True
    )
    return out.stdout.strip() or "unknown"


def cpu_name() -> str:
    try:
        for line in Path("/proc/cpuinfo").read_text().splitlines():
            if line.startswith("model name"):
                return line.split(":", 1)[1].strip()
    except OSError:
        pass
    return platform.processor() or platform.machine()


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--messages", type=int, default=1000)
    parser.add_argument("--warmup", type=int, default=5)
    parser.add_argument("--runs", type=int, default=30)
    args = parser.parse_args()
    if args.runs < 30:
        parser.error("at least 30 measured runs")

    messages = conversation(args.messages)
    total = fit(messages, 10**9, counter="chars").report.tokens_before
    budget = int(total * BUDGET_SHARE)
    results: dict[str, Any] = {}

    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
        json.dump(messages, f)
        path = Path(f.name)
    for counter in ("chars", "o200k"):
        o_total = fit(messages, 10**9, counter=counter).report.tokens_before
        o_budget = int(o_total * BUDGET_SHARE)
        results[f"rust_core_{counter}"] = rust_core(path, o_budget, counter, args.warmup, args.runs)
        results[f"python_binding_{counter}"] = measure(
            lambda c=counter, b=o_budget: fit(messages, b, counter=c), args.warmup, args.runs
        )
    path.unlink()

    ref_policy = reference.Policy()
    results["pure_python_chars"] = measure(
        lambda: reference.fit(messages, budget, ref_policy, reference.chars), args.warmup, args.runs
    )

    def slow_summary(_m: list[dict[str, Any]], _n: int) -> str:
        time.sleep(FAKE_DELAY_S)
        return "Earlier batches were checked; most passed."

    summarise = Policy(strategies=(Strategy.SUMMARIZE, Strategy.DROP_OLDEST))
    results["python_binding_summarize_fake_5ms"] = measure(
        lambda: fit(messages, budget, summarise, counter="chars", summarize=slow_summary),
        args.warmup,
        args.runs,
    )

    async def slow_summary_async(_m: list[dict[str, Any]], _n: int) -> str:
        await asyncio.sleep(FAKE_DELAY_S)
        return "Earlier batches were checked; most passed."

    loop = asyncio.new_event_loop()
    results["python_binding_summarize_async_fake_5ms"] = measure(
        lambda: loop.run_until_complete(
            fit_async(messages, budget, summarise, counter="chars", summarize=slow_summary_async)
        ),
        args.warmup,
        args.runs,
    )
    loop.close()

    summary: dict[str, Any] = {name: percentiles(samples) for name, samples in results.items()}
    summary["speedup_python_binding_vs_pure_python_p50"] = round(
        summary["pure_python_chars"]["p50_us"] / summary["python_binding_chars"]["p50_us"], 1
    )
    summary["summarize_overhead_p50_us"] = round(
        summary["python_binding_summarize_fake_5ms"]["p50_us"] - FAKE_DELAY_S * 1e6, 1
    )
    summary["summarize_async_overhead_p50_us"] = round(
        summary["python_binding_summarize_async_fake_5ms"]["p50_us"] - FAKE_DELAY_S * 1e6, 1
    )
    RESULTS.parent.mkdir(parents=True, exist_ok=True)
    RESULTS.write_text(
        json.dumps(
            {
                "command": "make bench",
                "messages": len(messages),
                "tokens_chars": total,
                "budget_share": BUDGET_SHARE,
                "warmup": args.warmup,
                "machine": {
                    "cpu": cpu_name(),
                    "os": platform.platform(),
                    "python": platform.python_version(),
                },
                "commit": git_commit(),
                "date": datetime.now(UTC).strftime("%Y-%m-%d"),
                "summary": summary,
                "raw_us": {k: [round(x, 1) for x in v] for k, v in results.items()},
            },
            indent=2,
        )
        + "\n"
    )
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
