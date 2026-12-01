"""Builds the static site in site/dist: the demo, the walkthrough video, usage, and the
latest benchmark numbers from bench/results. Deployed to Cloudflare by CI after a release."""

import html
import json
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "site" / "dist"
TEMPLATE = ROOT / "site" / "index.html"


def ms(us: float) -> str:
    return f"{us / 1000:.1f} ms"


def numbers_rows() -> str:
    bench = json.loads((ROOT / "bench/results/bench.json").read_text())
    stats = json.loads((ROOT / "bench/results/stats.json").read_text())
    b = bench["summary"]
    rows = [
        (
            "Fit 1k messages, Rust core (chars / o200k)",
            f"p50 {ms(b['rust_core_chars']['p50_us'])} / {ms(b['rust_core_o200k']['p50_us'])}",
        ),
        ("Fit 1k messages, from Python", f"p50 {ms(b['python_binding_chars']['p50_us'])}"),
        ("Pure-Python equivalent", f"p50 {ms(b['pure_python_chars']['p50_us'])}"),
        ("Speed-up over pure Python", f"{b['speedup_python_binding_vs_pure_python_p50']}×"),
        ("Tests", str(sum(stats["tests"].values()))),
        ("Line coverage (Rust)", f"{stats['coverage_rust_lines_pct']}%"),
        ("Rust source lines", f"{stats['loc_source']['Rust']:,}"),
    ]
    body = "\n".join(
        f"<tr><td>{html.escape(a)}</td><td>{html.escape(v)}</td></tr>" for a, v in rows
    )
    note = f"{bench['machine']['cpu']}, commit {bench['commit']}, {bench['date']}, {b['rust_core_chars']['runs']} runs"
    return body + f'\n<tr><td colspan="2" class="note">{html.escape(note)}</td></tr>'


def main() -> None:
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    page = TEMPLATE.read_text().replace("{{NUMBERS}}", numbers_rows())
    (OUT / "index.html").write_text(page)
    (OUT / "404.html").write_text(
        '<!doctype html><meta charset="utf-8"><title>Not found</title><p>Not found. <a href="/">Tailor</a></p>'
    )
    for src, dst in [
        ("assets/demo.gif", "demo.gif"),
        ("assets/demo.png", "demo.png"),
        ("docs/walkthrough.mp4", "walkthrough.mp4"),
        ("assets/logo-light.svg", "logo.svg"),
        ("bench/results/bench.json", "bench.json"),
        ("bench/results/stats.json", "stats.json"),
    ]:
        shutil.copy(ROOT / src, OUT / dst)
    print(f"site built in {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
