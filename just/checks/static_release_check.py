# /// script
# requires-python = ">=3.12"
# ///
"""Check that shipped builds stay statically linked Rust.

The wheel (bela-py, a cdylib) and every other workspace build must link the Rust standard library and the engine crates
statically. Dev-only build-speed changes (test layout, pydev profile) must
never change that. Checks, from `cargo metadata` alone (no build):

- no workspace package declares a Rust `dylib` crate type (one would make
  everything that links it load libstd and the engine at run time);
- no profile or config sets `prefer-dynamic`.

With `--artifact PATH` (a built extension or C library, repeatable), also
inspects its dynamic dependencies (otool -L, ldd or dumpbin /dependents)
and fails if it needs a Rust standard library or a workspace shared library.

    uv run just/checks/static_release_check.py [--artifact PATH ...]
"""

import argparse
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RUST_DYLIB = re.compile(
    r"(lib)?(std|test|sympy_bela[\w-]*)-[0-9a-f]+\.(dylib|so|dll)|bela_\w+\.(dylib|dll)"
)


def metadata_errors() -> list[str]:
    out = subprocess.run(
        ["cargo", "metadata", "--offline", "--no-deps", "--format-version", "1"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    errors = []
    for package in json.loads(out)["packages"]:
        for target in package["targets"]:
            if "dylib" in target["crate_types"]:
                errors.append(
                    f"{package['name']}: target {target['name']} is a Rust dylib"
                )
    for path in [ROOT / "Cargo.toml", *ROOT.glob(".cargo/config*")]:
        if "prefer-dynamic" in path.read_text(encoding="utf-8"):
            errors.append(f"{path.relative_to(ROOT)}: sets prefer-dynamic")
    return errors


def dependencies(artifact: Path) -> list[str]:
    if sys.platform == "darwin":
        command = ["otool", "-L", str(artifact)]
    elif sys.platform == "win32":
        command = ["dumpbin", "/dependents", str(artifact)]
    else:
        command = ["ldd", str(artifact)]
    if not shutil.which(command[0]):
        raise SystemExit(f"static-release-check: {command[0]} not found")
    return subprocess.run(
        command, capture_output=True, text=True, check=True
    ).stdout.splitlines()[1:]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--artifact", type=Path, action="append", default=[])
    args = parser.parse_args()
    errors = metadata_errors()
    for artifact in args.artifact:
        for line in dependencies(artifact):
            if RUST_DYLIB.search(line):
                errors.append(f"{artifact}: links {line.strip()}")
    for error in errors:
        print("static-release-check:", error)
    if not errors:
        checked = f" and {len(args.artifact)} artifact(s)" if args.artifact else ""
        print(f"static-release-check: ok (workspace metadata{checked})")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
