# /// script
# requires-python = ">=3.12"
# ///
"""Collect SymPy answers from checkouts that kept a reference cache of their
own (`target/reference-cache`) in the one all checkouts of this machine share.

Safe because an entry is only a real SymPy answer, filed under the digest of
everything it depends on (SymPy/mpmath/Python versions, platform, hash seed,
the test file and cache code; see tests/py/support/reference_cache.py): an entry that
doesn't match this checkout's files is simply never looked up. Only
well-formed entries whose name, key and checksum agree are copied, and
existing entries are never overwritten. Nothing is ever written to another
worktree.

    uv run just/reference/seed_reference_cache.py            # from every worktree
    uv run just/reference/seed_reference_cache.py PATH ...   # from these checkouts
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import hashlib
import json
import os
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
CACHE = Path("target") / "reference-cache"


def worktrees():
    try:
        out = subprocess.run(
            ["git", "worktree", "list", "--porcelain"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=True,
            encoding="utf-8",
        ).stdout
    except (OSError, subprocess.CalledProcessError):
        return []
    return [
        Path(line.removeprefix("worktree "))
        for line in out.splitlines()
        if line.startswith("worktree ")
    ]


def valid(path):
    try:
        entry = json.loads(path.read_text(encoding="utf-8"))
        value = entry["value"]
        return (
            entry["key"] == path.stem
            and isinstance(value, str)
            and not value.startswith("ERR ")
            and entry["checksum"]
            == hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()
        )
    except (OSError, ValueError, KeyError, TypeError):
        return False


def seed(sources, target):
    target.mkdir(parents=True, exist_ok=True)
    have = {p.name for p in target.glob("*.json")}
    copied = 0
    for source in sources:
        directory = source / CACHE
        if not directory.is_dir():
            continue
        for path in directory.glob("*.json"):
            if path.name in have or not valid(path):
                continue
            fd, temp = tempfile.mkstemp(dir=target, suffix=".tmp")
            os.close(fd)
            try:
                shutil.copyfile(path, temp)
                os.replace(temp, target / path.name)
            finally:
                Path(temp).unlink(missing_ok=True)
            have.add(path.name)
            copied += 1
    return copied


def main(argv):
    sources = [Path(a) for a in argv] or worktrees()
    from tests.py.support.reference_cache import cache_directory

    copied = seed(sources, cache_directory())
    print(f"Reference cache: seeded {copied} SymPy answer(s) from other checkouts")


if __name__ == "__main__":
    main(sys.argv[1:])
