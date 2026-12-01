"""Sets one version across the Cargo workspace, the Python package and the Node package.
Called by semantic-release: `python3 scripts/set_version.py 0.2.0`."""

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def replace_version(path: Path, pattern: str, version: str) -> None:
    text = path.read_text()
    new, n = re.subn(pattern, rf"\g<1>{version}\g<2>", text, count=1, flags=re.M)
    if n != 1:
        sys.exit(f"no version found in {path}")
    path.write_text(new)


def main() -> None:
    version = sys.argv[1]
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        sys.exit(f"not a version: {version}")
    replace_version(
        ROOT / "Cargo.toml", r'(^\[workspace\.package\][^\[]*?^version = ")[^"]+(")', version
    )
    replace_version(ROOT / "bindings/python/pyproject.toml", r'(^version = ")[^"]+(")', version)
    package = ROOT / "bindings/node/package.json"
    data = json.loads(package.read_text())
    data["version"] = version
    package.write_text(json.dumps(data, indent=2) + "\n")
    subprocess.run(["cargo", "update", "--workspace", "--offline"], cwd=ROOT, check=False)
    print(f"version set to {version}")


if __name__ == "__main__":
    main()
