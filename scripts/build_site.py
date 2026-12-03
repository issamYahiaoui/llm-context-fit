"""Builds the static site in site/dist: the home page with the demo, the walkthrough and the
latest numbers, the 404 page, and the playground with the WebAssembly core from `make wasm`.
Deployed to Cloudflare by CI after a release."""

import html
import json
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / "site"
OUT = SITE / "dist"
WASM = ROOT / "target" / "site-wasm"
WASM_FILES = ["llm_context_fit_wasm.js", "llm_context_fit_wasm_bg.wasm"]

STATIC = [
    "ink.css",
    "tailor.css",
    "theme.js",
    "ink.js",
    "logo.svg",
    "playground/playground.js",
    "playground/presets.js",
]
ASSETS = [
    ("assets/demo.gif", "demo.gif"),
    ("assets/demo.png", "demo.png"),
    ("docs/walkthrough.mp4", "walkthrough.mp4"),
    ("bench/results/bench.json", "bench.json"),
    ("bench/results/stats.json", "stats.json"),
]
PAGES = {
    "index.html": "index.html",
    "404.html": "404.html",
    "playground/index.html": "playground/index.html",
}


def ms(us: float) -> str:
    return f"{us / 1000:.1f} ms"


def numbers() -> tuple[str, str]:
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
        f'<tr><td>{html.escape(a)}</td><td class="num">{html.escape(v)}</td></tr>' for a, v in rows
    )
    note = (
        f"{bench['machine']['cpu']}, commit {bench['commit']}, {bench['date']}, "
        f"{b['rust_core_chars']['runs']} runs."
    )
    return body, html.escape(note)


def render(template: str, page: str) -> str:
    current = ' aria-current="page"' if page.startswith("playground/") else ""
    header = (SITE / "header.html").read_text().replace("{{PLAYGROUND_CURRENT}}", current)
    text = (
        template.replace("{{HEAD}}", (SITE / "head.html").read_text().rstrip())
        .replace("{{HEADER}}", header.rstrip())
        .replace("{{FOOTER}}", (SITE / "footer.html").read_text().rstrip())
    )
    if "{{NUMBERS}}" in text:
        rows, note = numbers()
        text = text.replace("{{NUMBERS}}", rows).replace("{{NUMBERS_NOTE}}", note)
    if "{{" in text:
        sys.exit(f"{page}: unfilled placeholder left")
    return text


def copy(src: Path, dst: Path) -> None:
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy(src, dst)


def main() -> None:
    missing = [name for name in WASM_FILES if not (WASM / name).exists()]
    if missing:
        sys.exit(f"missing {', '.join(missing)} in {WASM.relative_to(ROOT)}: run `make wasm` first")
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    for src, dst in PAGES.items():
        target = OUT / dst
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(render((SITE / src).read_text(), src))
    for name in STATIC:
        copy(SITE / name, OUT / name)
    for font in sorted((SITE / "fonts").iterdir()):
        copy(font, OUT / "fonts" / font.name)
    for name in WASM_FILES:
        copy(WASM / name, OUT / "playground" / "pkg" / name)
    for src, dst in ASSETS:
        copy(ROOT / src, OUT / dst)
    print(f"site built in {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
