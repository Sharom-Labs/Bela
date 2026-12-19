# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Audit the three producer captures and reject undocumented output changes."""

import argparse
import json
from collections import Counter
from pathlib import Path


def capture(path):
    rows = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        row = json.loads(line)
        value = tuple(row.pop(key, None) for key in ("status", "bytes", "structure"))
        key = json.dumps(row, sort_keys=True)
        if key in rows:
            raise ValueError(f"duplicate input in {path}: {key}")
        rows[key] = value
    if len(rows) != 384:
        raise ValueError(f"{path}: expected 384 seeded cases, got {len(rows)}")
    return rows


def compare(base, fixed, ref, *, dialect):
    if base.keys() != fixed.keys() or base.keys() != ref.keys():
        raise ValueError("capture inputs differ")
    counts = Counter()
    failures = []
    for key, old in base.items():
        case = json.loads(key)
        family = case["family"]
        new, pinned = fixed[key], ref[key]
        adoption = (
            family == "rotations" and case["model"] == "from_matrix" and case["a"] == 0
        )
        correction = old[0] == pinned[0] == "wrong" and new[0] == "pass"
        for name, row in (("before", old), ("after", new), ("pinned", pinned)):
            counts[family, name, row[0]] += 1
        counts[family, "changed from base", old[1:] != new[1:]] += 1
        counts[family, "differs from pinned", pinned[1:] != new[1:]] += 1
        if new[0] not in {"pass", "declined"} or old[0] == "wrong" and new[0] != "pass":
            failures.append(("not corrected", key, old, new))
        if old[1:] != new[1:] and not (adoption and correction):
            failures.append(("unapproved output delta", key, old, new, pinned))
        if dialect and new[1:] != pinned[1:] and not (adoption and correction):
            failures.append(("unapproved dialect delta", key, new, pinned))
    return counts, failures


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "directory",
        type=Path,
        help="directory with reference and before/after captures",
    )
    args = parser.parse_args()
    path = args.directory
    ref = capture(path / "reference.jsonl")
    ok = True
    for backend in ("native", "dialect"):
        base, fixed = (
            capture(path / f"{phase}-{backend}.jsonl") for phase in ("before", "after")
        )
        counts, failures = compare(base, fixed, ref, dialect=backend == "dialect")
        for keys, n in sorted(counts.items()):
            print(backend, *keys, n)
        for entry in failures:
            print(backend, *entry)
        ok &= not failures
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
