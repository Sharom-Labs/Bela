# /// script
# requires-python = ">=3.12"
# ///
"""Compare matched replay ledgers, then account for optional Rubi retries."""

import argparse
import hashlib
import json
from collections import Counter
from pathlib import Path

KINDS = {"proven-by-exact-check", "certified-at-points", "refuted", "unknown"}
INPUT_KEYS = ("origin", "source", "variable", "desc")


def ledger(path):
    data = path.read_bytes()
    rows = [json.loads(line) for line in data.splitlines()]
    assert all(row["kind"] in KINDS for row in rows), path
    print(f"{path}: {len(rows)} rows, sha256={hashlib.sha256(data).hexdigest()}")
    return rows


def identity(row):
    return tuple(row.get(key) for key in INPUT_KEYS)


def counts(rows):
    return dict(sorted(Counter(row["kind"] for row in rows).items()))


def compare(before, after):
    assert list(map(identity, before)) == list(map(identity, after)), (
        "different inputs/order"
    )
    print("before", counts(before), "after", counts(after))
    for keys, count in sorted(
        Counter((a["kind"], b["kind"]) for a, b in zip(before, after)).items()
    ):
        print(*keys, count)


def retry(primary, retries):
    selected = [
        r
        for r in primary
        if r["kind"] == "unknown" and r["reason"] == "unevaluated integral"
    ]
    assert list(map(identity, selected)) == list(map(identity, retries)), (
        "missing or reordered retries"
    )
    by_id = {row["origin"]: row for row in retries}
    assert len(by_id) == len(retries), "non-unique origin"
    # Do not replace unrelated primary verdicts or filter refuted proposals.
    return [by_id.get(row["origin"], row) for row in primary]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("replay", type=Path)
    parser.add_argument("--rubi-retry", type=Path)
    args = parser.parse_args()
    totals = []
    for op in ("factor", "integrate"):
        compare(
            ledger(args.baseline / f"{op}.jsonl"),
            rows := ledger(args.replay / f"{op}.jsonl"),
        )
        if args.rubi_retry and op == "integrate":
            retries = ledger(args.rubi_retry)
            combined = retry(rows, retries)
            print("retry only", counts(retries), "combined integrate", counts(combined))
            for row in retries:
                if row["kind"] == "refuted":
                    print("Rubi refutation", json.dumps(row))
        else:
            combined = rows
        totals.extend(combined)
        for row in rows:
            if row["kind"] == "refuted":
                print(f"{op} refutation", json.dumps(row))
    print("final total", counts(totals))


if __name__ == "__main__":
    main()
