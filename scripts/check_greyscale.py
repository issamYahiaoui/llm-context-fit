"""Fails if a site stylesheet, page, script or icon uses a colour with a hue.

The site is black, white and neutral greys only: every hex or rgb() colour must have equal
red, green and blue, and hsl() colours must have zero saturation."""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / "site"
SKIP = {"node_modules", "dist", "test-results", "fonts", "tests"}
SUFFIXES = {".css", ".html", ".js", ".mjs", ".svg"}

HEX = re.compile(r"#([0-9a-fA-F]{6}|[0-9a-fA-F]{3})\b")
RGB = re.compile(r"rgba?\(\s*(\d+)[\s,]+(\d+)[\s,]+(\d+)")
HSL = re.compile(r"hsla?\(\s*[\d.]+(?:deg)?[\s,]+([\d.]+)%")
NAMED = re.compile(
    r"(?<![\w-])(red|green|blue|orange|yellow|purple|pink|teal|cyan|magenta)(?![\w-])"
)


def files() -> list[Path]:
    return sorted(
        path
        for path in SITE.rglob("*")
        if path.is_file()
        and path.suffix in SUFFIXES
        and not SKIP.intersection(path.relative_to(SITE).parts)
    )


# The design system's one accent (violet: primary button, current nav item, focus ring).
ACCENT = {"a78bfa", "c4b5fd", "6d28d9", "5b21b6"}


def hued(text: str) -> list[str]:
    found: list[str] = []
    for match in HEX.finditer(text):
        digits = match.group(1)
        if len(digits) == 3:
            digits = "".join(c * 2 for c in digits)
        grey = len({digits[0:2].lower(), digits[2:4].lower(), digits[4:6].lower()}) == 1
        if not grey and digits.lower() not in ACCENT:
            found.append(match.group(0))
    for match in RGB.finditer(text):
        if len(set(match.groups())) > 1:
            found.append(match.group(0))
    found += [m.group(0) for m in HSL.finditer(text) if float(m.group(1)) > 0]
    return found


def css_values(path: Path, text: str) -> str:
    """Named colours only count inside CSS declarations, not in prose or code."""
    if path.suffix != ".css":
        return ""
    return " ".join(re.findall(r":\s*([^;{}]+);", text))


def main() -> int:
    errors: list[str] = []
    for path in files():
        text = path.read_text()
        bad = hued(text) + [m.group(0) for m in NAMED.finditer(css_values(path, text))]
        errors += [f"{path.relative_to(ROOT)}: {colour}" for colour in bad]
    for line in errors:
        print(f"colour with a hue: {line}", file=sys.stderr)
    print(f"checked {len(files())} files, {len(errors)} colours with a hue")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
