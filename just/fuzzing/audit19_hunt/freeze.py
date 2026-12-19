# /// script
# requires-python = ">=3.12"
# ///
"""Append all confirmed, subsequently repaired cases to the audit replay."""

import argparse
import sys
from pathlib import Path

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from just.fuzzing.hunt_guard.import_rows import dumps, identifier, rows
from just.fuzzing.hunt_guard.pins import freeze_family

BAD = {"correct-generic-only", "refuted"}
GOOD = {"correct-with-conditions", "declined"}


def load(path):
    result = {}
    for row in rows(path):
        if row["backend"] == "reference":
            continue
        key = row["backend"], dumps(row["case"])
        if key in result or row["status"] not in GOOD | BAD:
            raise ValueError(f"duplicate or uncertified observation: {row}")
        result[key] = row
    if len(result) != 720:
        raise ValueError(f"incomplete ledger: {len(result)} rows")
    return result


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("baseline", type=Path)
    ap.add_argument("verified", type=Path)
    args = ap.parse_args()
    before, after = load(args.baseline), load(args.verified)
    if before.keys() != after.keys():
        raise ValueError("baseline and verified cases differ")
    output, gates = [], set()
    for key, original in before.items():
        verified = after[key]
        if verified["status"] not in GOOD or verified.get("failures"):
            raise ValueError(f"uncorrected result: {verified}")
        if original["status"] not in BAD:
            continue
        if not original.get("failures"):
            raise ValueError(f"no refuting fiber: {original}")
        backend, case = original["backend"], original["case"]
        group = backend, case["model"]
        output.append(
            dumps(
                {
                    "backend": backend,
                    "case": case,
                    "certificate": "exact parameter fibers and original-problem preservation",
                    "gate": group not in gates,
                    "id": identifier("audit19", case, backend),
                    "source": "correctness-audit-19/verified.jsonl",
                    "status": verified["status"],
                }
            )
        )
        gates.add(group)
    if not output:
        raise ValueError("no confirmed cases")
    payload = ("\n".join(output) + "\n").encode("utf-8")
    freeze_family("audit19", payload)


if __name__ == "__main__":
    main()
