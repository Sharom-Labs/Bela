# /// script
# requires-python = ">=3.11"
# ///
"""Format Cargo modules and operation sources hidden behind generated includes."""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import subprocess

from just.native._native_layout import all_ops_dirs

ROOT = Path(__file__).resolve().parents[2]


def commands(check: bool = False, root: Path = ROOT) -> list[list[str]]:
    """Keep commands bounded for Windows while covering every routed source."""
    flag = ["--check"] if check else []
    result = [["cargo", "fmt", "--all", *flag]]
    files = sorted(
        path.relative_to(root).as_posix()
        for directory in all_ops_dirs(root)
        for path in directory.rglob("*.rs")
    )
    for offset in range(0, len(files), 128):
        result.append(
            [
                "rustfmt",
                "--edition",
                "2024",
                "--config",
                "skip_children=true",
                *flag,
                *files[offset : offset + 128],
            ]
        )
    return result


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    for command in commands(args.check):
        subprocess.run(command, cwd=ROOT, check=True)


if __name__ == "__main__":
    main()
