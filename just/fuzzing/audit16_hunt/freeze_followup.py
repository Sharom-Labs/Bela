# /// script
# requires-python = ">=3.12"
# ///
"""Freeze only the newly certified essential jets in the audit17 replay family."""

import argparse
import sys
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
        if case.get("model") == "exp" and case["op"] in ("series", "nseries")
        for backend in ("native", "dialect")
    }
    seen = set()
    output = []
    for record in rows(args.ledger):
        backend, case = record["backend"], record["case"]
        key = backend, dumps(case)
        if key not in expected:
            continue
        if key in seen or record["status"] != "pass":
            raise ValueError(f"duplicate or uncertified observation: {record}")
        seen.add(key)
        output.append(
            dumps(
                {
                    "backend": backend,
                    "case": case,
                    "certificate": record["certificate"],
                    "gate": case["a"]
                    in (1, 2),  # even/odd powers, both directions and APIs
                    "id": identifier("audit17", case, backend),
                    "source": "correctness-audit-17/final.jsonl",
                    "status": "pass",
                }
            )
        )
    if expected != seen:
        raise ValueError(f"missing {len(expected - seen)} observations")
    data = ("\n".join(output) + "\n").encode("utf-8")
    freeze_family("audit17", data)


if __name__ == "__main__":
    main()
