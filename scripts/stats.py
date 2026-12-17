"""Generates the README's "By the numbers" table. Numbers are measured, never typed.

`make stats` measures everything, writes `bench/results/stats.json` and rewrites the table
between the STATS markers in README.md. `make stats-check` re-measures the reproducible
numbers, compares them with the committed JSON, and fails if the README table does not match
it. Timings (test wall time, benchmark) are kept as committed, with machine, commit and date.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import time
import tomllib
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
STATS = ROOT / "bench" / "results" / "stats.json"
BENCH = ROOT / "bench" / "results" / "bench.json"
README = ROOT / "README.md"
START, END = "<!-- STATS:START -->", "<!-- STATS:END -->"
HEAD_START, HEAD_END = "<!-- HEADLINE:START -->", "<!-- HEADLINE:END -->"

SOURCE = {
    "Rust": [
        "crates/tailor-core/src",
        "crates/tailor-cli/src",
        "bindings/python/src",
        "bindings/node/src",
        "bindings/wasm/src",
    ],
    "Python": ["bindings/python/python"],
    "TypeScript": ["bindings/node/lib"],
}
TESTS = {
    "Rust": ["crates/tailor-core/tests", "crates/tailor-cli/tests"],
    "Python": ["bindings/python/tests"],
    "TypeScript": ["bindings/node/test"],
    "JavaScript": ["bindings/wasm/test"],
}
RUST_CRATES = ["-p", "tailor-core", "-p", "tailor-cli", "-p", "llm-context-fit-wasm"]
# Unit tests living in `#[cfg(test)]` modules are counted as source lines by tokei.


def run(cmd: list[str], cwd: Path = ROOT, env: dict[str, str] | None = None) -> str:
    out = subprocess.run(cmd, cwd=cwd, check=True, capture_output=True, text=True, env=env)
    return out.stdout


def lines_of_code(paths: dict[str, list[str]]) -> dict[str, int]:
    out: dict[str, int] = {}
    for language, dirs in paths.items():
        data = json.loads(run(["tokei", "--output", "json", *dirs]))
        out[language] = int(data.get(language, {}).get("code", 0))
    return out


def count_tests() -> dict[str, int]:
    rust = run(
        [
            "cargo",
            "test",
            "--release",
            "-q",
            *RUST_CRATES,
            "--",
            "--list",
        ]
    )
    py = run(
        ["uv", "run", "--no-sync", "pytest", "--collect-only", "-q"],
        cwd=ROOT / "bindings/python",
    )
    report = ROOT / "target" / "vitest-report.json"
    run(
        ["pnpm", "exec", "vitest", "run", "--reporter=json", f"--outputFile={report}"],
        cwd=ROOT / "bindings/node",
    )
    return {
        "Rust": sum(1 for line in rust.splitlines() if line.endswith(": test")),
        "Python": sum(1 for line in py.splitlines() if "::" in line),
        "TypeScript": int(json.loads(report.read_text())["numTotalTests"]),
    }


def wall_time() -> float:
    start = time.monotonic()
    run(["cargo", "test", "--release", "-q", *RUST_CRATES])
    run(["uv", "run", "--no-sync", "pytest", "-q"], cwd=ROOT / "bindings/python")
    run(["pnpm", "exec", "vitest", "run"], cwd=ROOT / "bindings/node")
    return round(time.monotonic() - start, 1)


def rust_coverage() -> float:
    env = {**os.environ, "PROPTEST_RNG_SEED": "20261201"}
    data = json.loads(
        run(
            [
                "cargo",
                "llvm-cov",
                "--release",
                *RUST_CRATES,
                "--summary-only",
                "--json",
            ],
            env=env,
        )
    )
    return round(data["data"][0]["totals"]["lines"]["percent"], 1)


def direct_dependencies() -> dict[str, int]:
    core = tomllib.loads((ROOT / "crates/tailor-core/Cargo.toml").read_text())
    pyproject = tomllib.loads((ROOT / "bindings/python/pyproject.toml").read_text())
    package = json.loads((ROOT / "bindings/node/package.json").read_text())
    return {
        "Rust core": len(core["dependencies"]),
        "Python package": len(pyproject["project"]["dependencies"]),
        "Node package": len(package["dependencies"]),
    }


# CLI builds by Cargo features: the default has both exact encodings.
CLI_BUILDS = {
    "CLI o200k only": ["--no-default-features", "--features", "o200k"],
    "CLI chars only": ["--no-default-features"],
    "CLI binary": [],
}


def sizes() -> dict[str, int]:
    out: dict[str, int] = {}
    # The default build goes last so target/release/tailor is the usual binary afterwards.
    for name, features in CLI_BUILDS.items():
        run(["cargo", "build", "--release", "-q", "-p", "tailor-cli", *features])
        out[name] = (ROOT / "target/release/tailor").stat().st_size
    addon = next((ROOT / "bindings/node/native").glob("*.node"))
    out["Node addon"] = addon.stat().st_size
    run(["make", "wasm"])
    out["WebAssembly module"] = (
        (ROOT / "target/site-wasm/llm_context_fit_wasm_bg.wasm").stat().st_size
    )
    return out


def reproducible() -> dict[str, Any]:
    return {
        "loc_source": lines_of_code(SOURCE),
        "loc_tests": lines_of_code(TESTS),
        "tests": count_tests(),
        "dependencies": direct_dependencies(),
    }


def measure() -> dict[str, Any]:
    return {
        **reproducible(),
        "coverage_rust_lines_pct": rust_coverage(),
        "test_wall_time_s": wall_time(),
        "sizes_bytes": sizes(),
        "commit": run(["git", "rev-parse", "--short", "HEAD"]).strip(),
        "date": time.strftime("%Y-%m-%d", time.gmtime()),
    }


def mib(n: int) -> str:
    return f"{n / 1024 / 1024:.1f} MiB"


def ms(us: float) -> str:
    return f"{us / 1000:.1f} ms"


def render(stats: dict[str, Any], bench: dict[str, Any]) -> str:
    src, tst, tests = stats["loc_source"], stats["loc_tests"], stats["tests"]
    deps, size, b = stats["dependencies"], stats["sizes_bytes"], bench["summary"]
    where = f"{bench['machine']['cpu']}, commit `{bench['commit']}`, {bench['date']}"
    runs = b["rust_core_chars"]["runs"]
    rows = [
        (
            "Source lines",
            " · ".join(f"{k} {v:,}" for k, v in src.items()),
            "`tokei`, code lines only; unit tests in `#[cfg(test)]` count as source",
        ),
        (
            "Test lines",
            " · ".join(f"{k} {v:,}" for k, v in tst.items()),
            "`tokei` over the test directories",
        ),
        (
            "Tests",
            f"{sum(tests.values())} ({' · '.join(f'{k} {v}' for k, v in tests.items())})",
            "`cargo test -- --list`, `pytest --collect-only`, vitest JSON report; a property test counts once",
        ),
        (
            "Line coverage",
            f"{stats['coverage_rust_lines_pct']}% (Rust crates)",
            "`cargo llvm-cov`, fixed proptest seed",
        ),
        (
            "Test suite wall time",
            f"{stats['test_wall_time_s']} s",
            f"all three suites, release build, commit `{stats['commit']}`, {stats['date']}",
        ),
        (
            "Direct runtime dependencies",
            " · ".join(f"{k} {v}" for k, v in deps.items()),
            "manifests",
        ),
        (
            "Build size",
            f"CLI {mib(size['CLI binary'])} · Node addon {mib(size['Node addon'])}",
            "release, stripped, linux x86_64, default features; most of it is the prebuilt o200k and cl100k tables (ADR 3)",
        ),
        (
            "WebAssembly module",
            f"{size['WebAssembly module'] / 1024:.0f} KiB",
            "`make wasm`: chars only, as the playground and a Worker load it",
        ),
        (
            "Smaller CLI builds",
            f"o200k only {mib(size['CLI o200k only'])} · chars only {mib(size['CLI chars only'])}",
            "same build with `--no-default-features --features o200k`, and with `--no-default-features`",
        ),
        (
            "Fit 1k messages, Rust core",
            f"p50 {ms(b['rust_core_chars']['p50_us'])} · p95 {ms(b['rust_core_chars']['p95_us'])} (chars) · p50 {ms(b['rust_core_o200k']['p50_us'])} · p95 {ms(b['rust_core_o200k']['p95_us'])} (o200k)",
            f"`make bench`, {runs} runs after warm-up, budget {int(bench['budget_share'] * 100)}% of input; {where}",
        ),
        (
            "Fit 1k messages, from Python",
            f"p50 {ms(b['python_binding_chars']['p50_us'])} · p95 {ms(b['python_binding_chars']['p95_us'])} (chars)",
            "includes converting messages in and out of the binding",
        ),
        (
            "Pure-Python equivalent",
            f"p50 {ms(b['pure_python_chars']['p50_us'])} · p95 {ms(b['pure_python_chars']['p95_us'])} (chars)",
            "`bench/reference.py`, same algorithm, same output on every test vector",
        ),
        (
            "Speed-up over pure Python",
            f"{b['speedup_python_binding_vs_pure_python_p50']}× at p50",
            "binding vs `bench/reference.py`, both called from Python",
        ),
        (
            "Summariser overhead",
            f"p50 {ms(b['summarize_overhead_p50_us'])} beyond a fake with a fixed 5 ms delay",
            "fit time with the fake minus its delay",
        ),
        (
            "Async summariser overhead",
            f"p50 {ms(b['summarize_async_overhead_p50_us'])} beyond a fake with a fixed 5 ms delay",
            "`fit_async` time with an `asyncio.sleep` fake minus its delay; two fit passes",
        ),
    ]
    lines = ["| Metric | Value | How it was measured |", "|---|---|---|"]
    lines += [f"| {a} | {v} | {h} |" for a, v, h in rows]
    lines.append("")
    lines.append(
        "Raw data: [`bench/results/stats.json`](bench/results/stats.json), [`bench/results/bench.json`](bench/results/bench.json)."
    )
    return "\n".join(lines)


def headline(bench: dict[str, Any]) -> str:
    b = bench["summary"]
    return (
        f"Fitting a {bench['messages']:,}-message agent conversation to a quarter of its size takes the "
        f"Rust core **{ms(b['rust_core_o200k']['p50_us'])}** at p50 with exact o200k counts "
        f"({ms(b['rust_core_chars']['p50_us'])} with the character estimate). Called from Python it is "
        f"**{b['speedup_python_binding_vs_pure_python_p50']}× faster** than the same algorithm in pure "
        "Python, which produces identical output on every test vector. "
        f"{b['rust_core_chars']['runs']} runs after warm-up on {bench['machine']['cpu']}, commit "
        f"`{bench['commit']}`, {bench['date']}. Reproduce with `make bench`."
    )


def replace_between(text: str, start: str, end: str, block: str) -> str:
    pattern = re.compile(re.escape(start) + ".*?" + re.escape(end), re.S)
    if not pattern.search(text):
        sys.exit(f"README.md has no {start} marker")
    return pattern.sub(lambda _m: f"{start}\n{block}\n{end}", text)


def replace_block(text: str, block: str) -> str:
    return replace_between(text, START, END, block)


def update_readme(text: str, stats: dict[str, Any], bench: dict[str, Any]) -> str:
    text = replace_block(text, render(stats, bench))
    return replace_between(text, HEAD_START, HEAD_END, headline(bench))


def check() -> int:
    committed = json.loads(STATS.read_text())
    fresh = reproducible()
    errors = [
        f"{key}: committed {committed[key]} but measured {value}"
        for key, value in fresh.items()
        if committed[key] != value
    ]
    expected = update_readme(README.read_text(), committed, json.loads(BENCH.read_text()))
    if expected != README.read_text():
        errors.append("README table does not match bench/results/*.json")
    for e in errors:
        print(f"stats-check: {e}", file=sys.stderr)
    if errors:
        print(
            "Run `make stats` (and `make bench` if the benchmark changed) and commit.",
            file=sys.stderr,
        )
    return 1 if errors else 0


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    if parser.parse_args().check:
        sys.exit(check())
    stats = measure()
    STATS.parent.mkdir(parents=True, exist_ok=True)
    STATS.write_text(json.dumps(stats, indent=2) + "\n")
    README.write_text(update_readme(README.read_text(), stats, json.loads(BENCH.read_text())))
    print(render(stats, json.loads(BENCH.read_text())))


if __name__ == "__main__":
    main()
