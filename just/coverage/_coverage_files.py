"""Append-only native coverage guards: frozen legacy list plus owned area files."""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


from collections import defaultdict


def entries(text: str) -> list[str]:
    return [
        line
        for raw in text.splitlines()
        if (line := raw.strip()) and not line.startswith("#")
    ]


def files(root: Path, *, legacy: Path | None = None) -> list[Path]:
    legacy = legacy if legacy is not None else root / "tests/native_coverage.txt"
    return ([legacy] if legacy.exists() else []) + sorted(
        legacy.with_suffix("").glob("*.txt")
    )


def listed(root: Path, *, legacy: Path | None = None) -> list[str]:
    return list(
        dict.fromkeys(
            name
            for path in files(root, legacy=legacy)
            for name in entries(path.read_text(encoding="utf-8"))
        )
    )


def append(root: Path, names: list[str]) -> None:
    """New guards go only to their owning area; never rewrite the legacy list."""
    grouped = defaultdict(list)
    have = set(listed(root))
    for name in sorted(set(names) - have):
        area = (
            "physics_quantum"
            if name.startswith("sympy.physics.quantum.")
            else name.split(".")[1]
        )
        grouped[area].append(name)
    for area, additions in sorted(grouped.items()):
        path = root / "tests/native_coverage" / f"{area}.txt"
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("a", encoding="utf-8", newline="") as stream:
            stream.writelines(name + "\n" for name in additions)
