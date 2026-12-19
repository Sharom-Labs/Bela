# /// script
# requires-python = ">=3.12"
# ///
"""Fetch and verify the pinned bela/corpora manifests (not their source files)."""

from __future__ import annotations

import argparse
import hashlib
import os
import re
import sys
import tempfile
import tomllib
import urllib.error
import urllib.request
from pathlib import Path, PurePosixPath
from urllib.parse import quote

ROOT = Path(__file__).resolve().parents[2]
LOCK = ROOT / "just/corpora.lock"
MIRROR_ENV = "BELA_CORPORA_MIRROR"


class Unavailable(OSError):
    """Verified bytes are not available locally or over the network."""


def cache_dir() -> Path:
    override = os.environ.get("BELA_CORPORA_CACHE")
    root = (
        Path(override).expanduser()
        if override
        else Path.home() / ".cache/bela/corpora"
    ).resolve()
    if root.is_relative_to(ROOT):
        raise ValueError("BELA_CORPORA_CACHE must be outside the bela worktree")
    return root


def safe_path(name: str) -> PurePosixPath:
    path = PurePosixPath(name)
    if (
        not path.parts
        or path.is_absolute()
        or any(p == ".." or ":" in p or "\\" in p for p in path.parts)
    ):
        raise ValueError(f"invalid corpus path: {name!r}")
    return path


def read_lock() -> tuple[str, dict[str, str]]:
    with LOCK.open("rb") as f:
        lock = tomllib.load(f)
    commit = lock.get("commit", "")
    manifests = lock.get("manifests", {})
    if not re.fullmatch(r"[0-9a-f]{40}", commit) or not manifests:
        raise ValueError(f"invalid corpus pin in {LOCK}")
    for name, checksum in manifests.items():
        safe_path(name)
        if not re.fullmatch(r"[0-9a-f]{64}", checksum):
            raise ValueError(f"invalid SHA-256 for {name} in {LOCK}")
    return commit, manifests


def check_bytes(data: bytes, checksum: str, what: str) -> None:
    if hashlib.sha256(data).hexdigest() != checksum:
        raise ValueError(f"SHA-256 mismatch: {what}")


def verified_download(path: Path, url: str, checksum: str, *, offline: bool) -> Path:
    """Recheck cache hits and publish only verified bytes, atomically."""
    if path.is_file():
        check_bytes(path.read_bytes(), checksum, str(path))
        return path
    if offline:
        raise Unavailable(f"offline: not cached: {path}")
    try:
        with urllib.request.urlopen(url, timeout=30) as response:
            data = response.read()
    except (urllib.error.URLError, TimeoutError) as exc:
        raise Unavailable(
            f"cannot fetch {url} (offline or unavailable): {exc}"
        ) from exc
    check_bytes(data, checksum, url)
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as out:
        tmp = Path(out.name)
    try:
        tmp.write_bytes(data)
        tmp.replace(path)
    finally:
        tmp.unlink(missing_ok=True)
    return path


def manifest_path(name: str, *, offline: bool = False) -> Path:
    commit, manifests = read_lock()
    if name not in manifests:
        raise ValueError(f"manifest is not pinned: {name}")
    path = cache_dir() / "manifests" / commit / safe_path(name)
    mirror = os.environ.get(MIRROR_ENV, "").rstrip("/")
    if not path.is_file() and not offline and not mirror:
        raise Unavailable(
            f"manifest is not cached; set {MIRROR_ENV} to a trusted raw mirror"
        )
    return verified_download(
        path,
        f"{mirror}/{commit}/manifests/{quote(name)}",
        manifests[name],
        offline=offline or not mirror,
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "names", nargs="*", help="manifest paths relative to manifests/"
    )
    parser.add_argument(
        "--offline", action="store_true", help="verify cached files only"
    )
    args = parser.parse_args()
    try:
        for name in args.names or read_lock()[1]:
            print(manifest_path(name, offline=args.offline))
    except (OSError, ValueError) as exc:
        print(f"corpora-fetch: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
