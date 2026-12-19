# /// script
# requires-python = ">=3.12"
# ///
"""Render four-way audit counts; reject incomplete or uncertified ledgers."""

import argparse
import json
from collections import Counter
from pathlib import Path

STATUSES = ("correct-with-conditions", "correct-generic-only", "refuted", "declined")
FAMILIES = {"integrals": 120, "solvers": 120, "limits": 60, "sums/products": 60}
BACKENDS = ("native", "dialect", "reference")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("ledger", type=Path)
    args = ap.parse_args()
    totals = Counter()
    seen = set()
    errors = []
    with args.ledger.open(encoding="utf-8") as f:
        for line in f:
            record = json.loads(line)
            engine, case, status = record["backend"], record["case"], record["status"]
            key = engine, json.dumps(case, sort_keys=True)
            if key in seen or engine not in BACKENDS or case["family"] not in FAMILIES:
                raise ValueError(f"duplicate/unknown record: {record}")
            seen.add(key)
            if status not in STATUSES:
                errors.append(record)
            totals[engine, case["family"], status] += 1
    if errors:
        raise SystemExit(f"{len(errors)} uncertified calls; first: {errors[0]}")
    print(
        "| Backend | Family | Correct with conditions | Generic only | Refuted | Declined |"
    )
    print("|---|---|---:|---:|---:|---:|")
    for engine in BACKENDS:
        for family, cardinality in FAMILIES.items():
            counts = [totals[engine, family, status] for status in STATUSES]
            if sum(counts) != cardinality:
                raise SystemExit(f"incomplete {engine}/{family}: {counts}")
            print("|", engine, "|", family, "|", " | ".join(map(str, counts)), "|")


if __name__ == "__main__":
    main()
