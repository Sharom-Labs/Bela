# /// script
# requires-python = ">=3.12"
# ///
"""Fetch permissively licensed CAS regression corpora into a cache.

Each source is pinned to an exact commit and stored outside the repository
(default the home-directory cache `.cache/bela/corpora`, override with BELA_CORPORA_CACHE). Nothing
is vendored: the converters (just/_corpora_*.py) read the cache. Only the
subtrees the converters use are kept. Licences (checked against the LICENSE
text after download) and provenance: docs/notes/corpora-2026-11-17.md.

    uv run just/corpora/corpora_fetch.py           # fetch (idempotent)
    uv run just/corpora/corpora_fetch.py --print   # print the cache directory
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
import subprocess
import urllib.request
import zipfile
from pathlib import Path, PurePosixPath

# name: (GitHub repo, commit, kept path prefixes, licence file, licence marker)
ZIP_SOURCES = {
    "fricas": (
        "fricas/fricas",
        "f6c146ab9517fd88a3ebe49c1e996616aee61c61",
        ("src/input/",),
        "LICENSE.txt",
        "Redistribution and use in source and binary forms",
    ),
    "fungrim": (
        "fredrik-johansson/fungrim",
        "b7c3ca6e565e1058638cab6ba2bc811090296767",
        ("pygrim/",),
        "LICENSE",
        "Permission is hereby granted",
    ),
    "symengine": (
        "symengine/symengine",
        "b0921c47d9a8f5683c95fc34fdf0047d1505dc78",
        ("symengine/tests/",),
        "LICENSE",
        "Permission is hereby granted",
    ),
}

# Reduce's repository is large (1.5 GB of history): a shallow, blob-filtered,
# sparse clone of just the package test inputs (.tst) and logs (.rlg).
REDUCE = (
    "https://github.com/reduce-algebra/reduce-algebra.git",
    "c15fb7cacb44248067de01d6239beac32b4a06ab",
)
REDUCE_PATTERNS = ["/packages/*/*.tst", "/packages/*/*.rlg", "/README"]


def cache_dir() -> Path:
    env = os.environ.get("BELA_CORPORA_CACHE")
    return Path(env) if env else Path.home() / ".cache" / "bela" / "corpora"


def _stamped(dest: Path, commit: str) -> bool:
    stamp = dest / ".bela-commit"
    return stamp.exists() and stamp.read_text(encoding="utf-8").strip() == commit


def fetch_zip(name, repo, commit, keep, lic_name, marker, root: Path) -> None:
    dest = root / name
    if _stamped(dest, commit):
        print(f"{name}: cached at {commit[:12]}")
        return
    url = f"https://codeload.github.com/{repo}/zip/{commit}"
    print(f"{name}: downloading {url}")
    with urllib.request.urlopen(url) as resp:
        data = resp.read()
    tmp = root / f".{name}.tmp"
    for d in (tmp, dest):
        if d.exists():
            shutil.rmtree(d)
    with zipfile.ZipFile(io.BytesIO(data)) as zf:
        for info in zf.infolist():
            parts = PurePosixPath(info.filename).parts
            if len(parts) < 2 or info.is_dir():
                continue
            rel = PurePosixPath(*parts[1:])
            if ".." in rel.parts or rel.is_absolute():
                continue
            s = str(rel)
            if s != lic_name and not any(s.startswith(k) for k in keep):
                continue
            target = tmp / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(zf.read(info))
    lic = tmp / lic_name
    if not lic.exists() or marker not in lic.read_text(
        errors="replace", encoding="utf-8"
    ):
        print(f"warning: {name} licence text not recognised", file=sys.stderr)
    tmp.replace(dest)
    (dest / ".bela-commit").write_text(commit + "\n", encoding="utf-8", newline="\n")
    print(f"{name}: {commit[:12]} -> {dest}")


def _git(*args, cwd=None):
    subprocess.run(["git", *args], cwd=cwd, check=True)


def fetch_reduce(root: Path) -> None:
    url, commit = REDUCE
    dest = root / "reduce"
    if _stamped(dest, commit):
        print(f"reduce: cached at {commit[:12]}")
        return
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    print(f"reduce: sparse fetch of {url} at {commit[:12]}")
    _git("init", "-q", cwd=dest)
    _git("remote", "add", "origin", url, cwd=dest)
    _git("config", "core.sparseCheckout", "true", cwd=dest)
    _git("sparse-checkout", "set", "--no-cone", *REDUCE_PATTERNS, cwd=dest)
    _git(
        "fetch", "-q", "--depth", "1", "--filter=blob:none", "origin", commit, cwd=dest
    )
    _git("checkout", "-q", "FETCH_HEAD", cwd=dest)
    shutil.rmtree(dest / ".git", ignore_errors=True)
    # The licence is stated in the top-level README (modified BSD for the
    # bulk of the tree, including packages/).
    lic = dest / "README"
    if not lic.exists() or "Redistribution and use" not in lic.read_text(
        errors="replace",
        encoding="utf-8",
    ):
        print("warning: reduce licence text not recognised", file=sys.stderr)
    (dest / ".bela-commit").write_text(commit + "\n", encoding="utf-8", newline="\n")
    print(f"reduce: {commit[:12]} -> {dest}")


def main() -> None:
    root = cache_dir()
    if "--print" in sys.argv:
        print(root)
        return
    root.mkdir(parents=True, exist_ok=True)
    only = [a for a in sys.argv[1:] if not a.startswith("-")]
    for name, spec in ZIP_SOURCES.items():
        if not only or name in only:
            fetch_zip(name, *spec, root)
    if not only or "reduce" in only:
        fetch_reduce(root)


if __name__ == "__main__":
    main()
