"""Sets one version across the Cargo workspace, the Python package and the Node package,
including the Python lockfile and the generated Node loader, which both carry it too.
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


def sync_python_lock(version: str) -> None:
    replace_version(
        ROOT / "bindings/python/uv.lock",
        r'(^name = "llm-context-fit"\nversion = ")[^"]+(")',
        version,
    )


def sync_node_loader(version: str) -> None:
    """The napi-rs loader compares platform packages against the version it was built with."""
    loader = ROOT / "bindings/node/native/index.cjs"
    text = loader.read_text()
    new, n = re.subn(
        r"(bindingPackageVersion !== '|expected )\d+\.\d+\.\d+", rf"\g<1>{version}", text
    )
    if n == 0:
        sys.exit(f"no version found in {loader}")
    loader.write_text(new)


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
    sync_python_lock(version)
    sync_node_loader(version)
    subprocess.run(["cargo", "update", "--workspace", "--offline"], cwd=ROOT, check=False)
    print(f"version set to {version}")


if __name__ == "__main__":
    main()
