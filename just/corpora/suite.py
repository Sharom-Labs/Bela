# /// script
# requires-python = ">=3.12"
# ///
"""Check pinned real-world corpora. Default: fixed sample; --full is opt-in."""

from __future__ import annotations

import argparse
import subprocess
import sys
from collections import Counter
from datetime import UTC, date, datetime
from pathlib import Path
from typing import Protocol

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

import slots

from just.corpora import pinned


class Corpus(Protocol):
    """An adapter supplies stable IDs, verified inputs and a regression check."""

    slice_size: int
    failures_issue: str

    def entries(self, *, offline: bool) -> dict[str, dict]: ...
    def fetch(self, entry: dict, *, offline: bool) -> Path: ...
    def prepare(self) -> None: ...
    def check(self, key: str, path: Path) -> None: ...


# Adding another corpus requires an adapter and its list files, not changes
# to selection, scheduling, outcome classification or recording.
CORPORA: dict[str, type[Corpus]] = {}
LISTS = ROOT / "tests/corpora/samples"
EPOCH = date(2026, 1, 1)


def lines(path: Path) -> list[str]:
    return [
        line
        for raw in path.read_text(encoding="utf-8").splitlines()
        if (line := raw.strip()) and not line.startswith("#")
    ]


def append(path: Path, ids: list[str]) -> int:
    existing = set(lines(path))
    added = [key for key in dict.fromkeys(ids) if key not in existing]
    if added:
        with path.open("a", encoding="utf-8", newline="\n") as f:
            f.write("\n".join(added) + "\n")
    return len(added)


def select(
    entries: dict[str, dict],
    fixed: list[str],
    required: list[str],
    *,
    sample: int | None = None,
    slice_day: date | None = None,
    slice_size: int = 200,
    full: bool = False,
) -> list[str]:
    # Explicit pins and permanent regression cases stay visible if a new
    # manifest removes one. The rotation only draws from live, nonfixed IDs.
    selected = dict.fromkeys([*required, *(fixed[:sample])])
    if full:
        selected.update(dict.fromkeys(sorted(entries)))
    elif slice_day:
        pool = sorted(set(entries) - set(fixed) - set(required))
        if pool:
            width = min(slice_size, len(pool))
            offset = ((slice_day - EPOCH).days * width) % len(pool)
            selected.update(
                dict.fromkeys(pool[(offset + i) % len(pool)] for i in range(width))
            )
    return list(selected)


def run(name: str, corpus: Corpus, args: argparse.Namespace) -> int:
    directory = LISTS / name
    passing = directory / "passing.txt"
    required = directory / "required.txt"
    known = set(lines(passing))
    counts: Counter[str] = Counter()
    ready = []
    new, regressions = [], []

    def notice(kind: str, key: str, reason: str = "") -> None:
        counts[kind] += 1
        if kind != "passed":
            print(
                f"{name}: {kind}: {key}" + (f": {reason}" if reason else ""),
                file=sys.stderr,
            )

    with slots.allot(1, f"{name} corpus inputs"):
        try:
            entries = corpus.entries(offline=args.offline)
        except pinned.Unavailable as exc:
            entries = None
            notice("skipped", "manifest", str(exc))
        if entries is not None:
            for key in select(
                entries,
                lines(directory / "fixed.txt"),
                lines(required),
                sample=args.sample,
                slice_day=args.date if args.slice else None,
                slice_size=corpus.slice_size,
                full=args.full,
            ):
                if key not in entries:
                    notice("skipped", key, "not in the pinned manifest")
                    continue
                try:
                    ready.append(
                        (key, corpus.fetch(entries[key], offline=args.offline))
                    )
                except pinned.Unavailable as exc:
                    notice("skipped", key, str(exc))

    if ready:
        # A translator may build and take the machine-wide build lock. Do not
        # hold a CPU slot while waiting for it.
        corpus.prepare()
        with slots.allot(1, f"{name} corpus checks"):
            for key, path in ready:
                try:
                    corpus.check(key, path)
                except (ValueError, subprocess.TimeoutExpired) as exc:
                    if key in known:
                        regressions.append(key)
                        notice("regressed", key, str(exc))
                    else:
                        notice("known failure", key, f"{exc} ({corpus.failures_issue})")
                else:
                    if key in known:
                        notice("passed", key)
                    else:
                        new.append(key)
                        notice("newly passing", key)

    if args.record:
        appended = append(passing, new)
        promoted = append(required, regressions)
        if appended or promoted:
            print(
                f"{name}: recorded {appended} passes and {promoted} permanent regression cases",
                file=sys.stderr,
            )
    elif regressions:
        print(
            f"{name}: use --record on the same selection to keep regressions in the fixed sample",
            file=sys.stderr,
        )
    print(
        f"{name}: passed={counts['passed']} newly-passing={counts['newly passing']} "
        f"regressed={counts['regressed']} known-failures={counts['known failure']} "
        f"skipped={counts['skipped']}"
    )
    return int(bool(regressions))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "names", nargs="*", help=f"corpora: {', '.join(CORPORA)} (default: all)"
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--slice", action="store_true", help="add the UTC date's rotating slice"
    )
    mode.add_argument(
        "--full", action="store_true", help="check all pinned entries (slow)"
    )
    parser.add_argument(
        "--sample", type=int, help="cap the fixed list; always include required cases"
    )
    parser.add_argument(
        "--date",
        type=date.fromisoformat,
        default=datetime.now(UTC).date(),
        help="override UTC date for --slice (YYYY-MM-DD)",
    )
    parser.add_argument(
        "--offline",
        action="store_true",
        help="skip uncached inputs instead of fetching them",
    )
    parser.add_argument(
        "--record",
        action="store_true",
        help="append new passes and promote regressions to required cases",
    )
    args = parser.parse_intermixed_args()
    if args.sample is not None and (args.full or args.sample < 1):
        parser.error(
            "--sample requires a positive count and cannot be used with --full"
        )
    names = dict.fromkeys(args.names or CORPORA)
    unknown = names.keys() - CORPORA.keys()
    if unknown:
        parser.error(f"unknown corpus: {', '.join(sorted(unknown))}")
    code = 0
    for name in names:
        try:
            code |= run(name, CORPORA[name](), args)
        except (OSError, ValueError, subprocess.CalledProcessError) as exc:
            print(f"{name}: corpus check could not run: {exc}", file=sys.stderr)
            code = 1
    return code


if __name__ == "__main__":
    sys.exit(main())
