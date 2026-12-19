# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Freeze the complete post-fix correctness-audit-16 ledger as a new replay family."""

import argparse
import sys
from collections import Counter
from pathlib import Path

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from just.fuzzing.audit16_hunt.cases import generate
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
        op = case["op"]
        if op in ("series", "nseries") and status in ("exception", "unresolved"):
            continue  # no certified ordinary power jet
        if status != "pass":
            raise ValueError(f"uncertified installed result: {record}")
        bucket = (
            backend,
            op,
            case.get("model"),
            case.get("side"),
            case.get("numer"),
            tuple(k for _, k in case.get("blocks", ())),
        )
        entry = {
            "backend": backend,
            "case": case,
            "status": "pass",
            "id": identifier("audit16", case, backend),
            "source": "correctness-audit-16/final.jsonl",
            "gate": not selected[bucket],
            "certificate": record["certificate"],
        }
        selected[bucket] += 1
        output.append(dumps(entry))
    if expected != seen:
        raise ValueError(
            f"incomplete campaign: missing {len(expected - seen)} observations"
        )
    data = ("\n".join(output) + "\n").encode("utf-8")
    freeze_family("audit16", data)


if __name__ == "__main__":
    main()
