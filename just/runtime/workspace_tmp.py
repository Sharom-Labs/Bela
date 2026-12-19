"""Scratch directories for tools that stage source or input-derived data."""

from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]


def workspace_tempdir(prefix: str) -> TemporaryDirectory:
    base = ROOT / "target" / "tool-tmp"
    if not base.resolve().is_relative_to(ROOT):
        raise ValueError(f"tool scratch path escapes the worktree: {base}")
    base.mkdir(parents=True, exist_ok=True)
    return TemporaryDirectory(prefix=prefix, dir=base)
