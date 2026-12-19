# /// script
# requires-python = ">=3.12"
# ///
"""Fetch Rubi 4.17.3 rules and its Mathematica-syntax test suite into a cache.

The sources are pinned to exact commits and stored outside the repository
(default the home-directory cache `.cache/bela/rubi`, override with BELA_RUBI_CACHE). Nothing is
vendored: the Rubi spike reads them from the cache. Both repositories are MIT
licensed (Albert D. Rich et al.); the script checks the LICENSE text.

    uv run just/rubi/rubi_fetch.py           # fetch (idempotent)
    uv run just/rubi/rubi_fetch.py --print   # print the cache directory
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import io
import os
import shutil
import urllib.request
import zipfile

SOURCES = {
    # Rubi tag 4.17.3.0 (same commit as 4.17.2.0).
    "Rubi": ("RuleBasedIntegration/Rubi", "f7fa0fd7bfacd326bc9e125473c5bad41cfad4e4"),
    # The test suite is not tagged for 4.17; pin master as fetched 2026-11-15.
    "MathematicaSyntaxTestSuite": (
        "RuleBasedIntegration/MathematicaSyntaxTestSuite",
        "32b79cedb8a5a80e82e6db9f67e9cdf88cf11217",
    ),
}


def cache_dir() -> Path:
    env = os.environ.get("BELA_RUBI_CACHE")
    return Path(env) if env else Path.home() / ".cache" / "bela" / "rubi"


def fetch(name: str, repo: str, commit: str, root: Path) -> None:
    dest = root / name
    stamp = dest / ".bela-commit"
    if stamp.exists() and stamp.read_text(encoding="utf-8").strip() == commit:
        print(f"{name}: cached at {commit[:12]}")
        return
    url = f"https://codeload.github.com/{repo}/zip/{commit}"
    print(f"{name}: downloading {url}")
    with urllib.request.urlopen(url) as resp:
        data = resp.read()
    if dest.exists():
        shutil.rmtree(dest)
    tmp = root / f".{name}.tmp"
    if tmp.exists():
        shutil.rmtree(tmp)
    with zipfile.ZipFile(io.BytesIO(data)) as zf:
        for info in zf.infolist():
            parts = Path(info.filename).parts
            # Strip the top-level "<repo>-<commit>/" directory; refuse escapes.
            rel = Path(*parts[1:]) if len(parts) > 1 else None
            if rel is None or ".." in rel.parts or rel.is_absolute():
                continue
            target = tmp / rel
            if info.is_dir():
                target.mkdir(parents=True, exist_ok=True)
            else:
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(zf.read(info))
    tmp.replace(dest)
    lic = next(iter(dest.glob("LICENSE*")), None)
    text = lic.read_text(errors="replace", encoding="utf-8") if lic else ""
    if "MIT License" not in text and "Permission is hereby granted" not in text:
        print(f"warning: {name} licence is not recognisably MIT", file=sys.stderr)
    stamp.write_text(commit + "\n", encoding="utf-8", newline="\n")
    print(f"{name}: {commit[:12]} -> {dest}")


def main() -> None:
    root = cache_dir()
    if "--print" in sys.argv:
        print(root)
        return
    root.mkdir(parents=True, exist_ok=True)
    for name, (repo, commit) in SOURCES.items():
        fetch(name, repo, commit, root)


if __name__ == "__main__":
    main()
