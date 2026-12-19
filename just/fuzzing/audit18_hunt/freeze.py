# /// script
# requires-python = ">=3.12"
# ///
"""Freeze verified fixes and safe declines from the parametric audit."""

import argparse
import sys
from pathlib import Path

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from just.fuzzing.audit18_hunt.run import generate
from just.fuzzing.hunt_guard.import_rows import dumps, identifier, rows
from just.fuzzing.hunt_guard.pins import freeze_family


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("ledger", type=Path)
    args = ap.parse_args()
    expected = {
        (backend, dumps(case))
        for case in generate()
        if case["model"]
        in {"laplace", "moment", "finiteexp", "affine", "homogeneous", "solve"}
        for backend in ("native", "dialect")
    }
    seen = set()
    output = []
    for record in rows(args.ledger):
        backend, case = record["backend"], record["case"]
        key = backend, dumps(case)
        if key not in expected:
            continue
        model = case["model"]
        wanted = (
            "declined"
            if model in {"affine", "homogeneous", "solve"}
            else "correct-with-conditions"
        )
        if key in seen or record["status"] != wanted or record.get("failures"):
            raise ValueError(f"duplicate or uncertified observation: {record}")
        if model == "solve" and not record.get("exception", "").startswith(
            "NotImplementedError: conditional affine"
        ):
            raise ValueError(f"not a verified conditional decline: {record}")
        if model in {"affine", "homogeneous"} and not record.get("declined"):
            raise ValueError(f"duplicate or uncertified observation: {record}")
        seen.add(key)
        output.append(
            dumps(
                {
                    "backend": backend,
                    "case": case,
                    "certificate": "exact parameter fibers; preserve the original problem on declined cells",
                    "gate": case["offset"] in (0, 1),
                    "id": identifier("audit18", case, backend),
                    "source": "correctness-audit-18/final.jsonl",
                    "status": wanted,
                }
            )
        )
    if expected != seen:
        raise ValueError(f"missing {len(expected - seen)} observations")
    data = ("\n".join(output) + "\n").encode("utf-8")
    freeze_family("audit18", data)


if __name__ == "__main__":
    main()
