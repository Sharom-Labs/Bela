# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Freeze the complete post-fix hunt-hard-15 ledger as a new replay family."""

import argparse
import sys
from collections import Counter
from pathlib import Path

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from just.fuzzing.hunt15_hunt.cases import generate
from just.fuzzing.hunt_guard.import_rows import dumps, identifier, rows
from just.fuzzing.hunt_guard.pins import freeze_family


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("ledger", type=Path)
    args = ap.parse_args()
    expected = {
        (backend, dumps(case))
        for case in generate()
        for backend in ("native", "dialect", "reference")
    }
    seen = set()
    selected = Counter()
    output = []
    for record in rows(args.ledger):
        backend, case, status = (record[k] for k in ("backend", "case", "status"))
        key = backend, dumps(case)
        if key not in expected or key in seen:
            raise ValueError(f"unexpected or duplicate observation: {key}")
        seen.add(key)
        if backend == "reference":
            continue
        if status == "unresolved" and case["op"] in ("is", "ask", "refine"):
            continue  # no positive certificate for an unknown fact/held refine
        if status != "pass":
            raise ValueError(f"uncertified installed result: {record}")
        op = case["op"]
        bucket = backend, op, case.get("model"), case.get("order"), case.get("fact")
        is_tiny_control = (
            case.get("model") == "tiny"
            and case["digits"] in (40, 100)
            and case["nums"] == [1]
        )
        entry = {
            "backend": backend,
            "case": case,
            "status": "pass",
            "id": identifier("hunt15", case, backend),
            "source": "hunt-hard-15/final.jsonl",
            "gate": is_tiny_control
            or (case.get("model") != "tiny" and not selected[bucket]),
            "certificate": record["certificate"],
        }
        selected[bucket] += 1
        output.append(dumps(entry))
    if expected != seen:
        raise ValueError(
            f"incomplete campaign: missing {len(expected - seen)} observations"
        )
    data = ("\n".join(output) + "\n").encode("utf-8")
    freeze_family("hunt15", data)


if __name__ == "__main__":
    main()
