# /// script
# requires-python = ">=3.12"
# dependencies = ["psutil>=7,<8", "mpmath>=1.1.0,<1.4"]
# ///
"""Audit cached ODE returns, optionally replaying on a new build."""

import argparse
import hashlib
import json
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "just"))
import slots

from just.benchmarks.cas_suite.ode_corpus import load
from just.benchmarks.cas_suite.ode_report import has_verified_branch, verified_wrong
from just.benchmarks.cas_suite.runner import supervise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--inputs", nargs="+", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--replay", action="store_true")
    parser.add_argument("--class-name")
    parser.add_argument(
        "--resume",
        action="store_true",
        help="resume a cached-candidate audit with an intact matching prefix",
    )
    parser.add_argument(
        "--exact-unresolved",
        action="store_true",
        help="recheck exact returns not cleanly verified in the baseline, instead of jets",
    )
    args = parser.parse_args()
    if args.resume and args.replay:
        parser.error("replays require a fresh output to avoid mixing builds")
    os.environ["SYMPY_GROUND_TYPES"] = "flint"
    interpreter = (
        ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    )
    command = [str(interpreter), "-u", "-m", "just.benchmarks.cas_suite.ode_worker"]
    with (
        slots.allot(1, label="ODE correctness audit"),
        args.output.open("a+" if args.resume else "x", encoding="utf-8") as out,
    ):
        corpus = {row["id"]: row for row in load()}
        selected = {}
        for path in args.inputs:
            with path.open(encoding="utf-8") as source:
                for row in map(json.loads, source):
                    if (
                        row["engine"] != "sympy_bela"
                        or not row["solve"].get("returned")
                        or bool(row["solve"].get("formal_series"))
                        == args.exact_unresolved
                        or (
                            args.exact_unresolved
                            and has_verified_branch(row)
                            and not verified_wrong(row)
                        )
                        or (args.class_name and row["class"] != args.class_name)
                    ):
                        continue
                    identity = row["id"]
                    assert corpus[identity]["source_sha256"] == row["source_sha256"]
                    assert identity not in selected
                    selected[identity] = row
        meta = {
            "rows": sorted(selected),
            "solve_replay": args.replay,
            "exact_unresolved": args.exact_unresolved,
            "solve_timeout": 8,
            "verify_timeout": 4,
            "setup_timeout": 15,
            "inputs_sha256": {
                str(p): hashlib.sha256(p.read_bytes()).hexdigest() for p in args.inputs
            },
        }
        sidecar = args.output.with_suffix(".run.json")
        previous = []
        if args.resume:
            if meta != json.loads(sidecar.read_text(encoding="utf-8")):
                parser.error("resume provenance mismatch")
            out.seek(0)
            previous = list(map(json.loads, out))
            if [r["id"] for r in previous] != meta["rows"][: len(previous)]:
                parser.error("resume rows are not an intact prefix")
            for r in previous:
                original = selected[r["id"]]
                if r["solve"] != original["solve"] or r["class"] != original["class"]:
                    parser.error("resume row differs from the cached input")
        else:
            sidecar.write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")
        completed = {r["id"] for r in previous}
        for identity, row in sorted(selected.items()):
            if identity in completed:
                continue
            request = {**corpus[identity], "engine": "sympy_bela"}
            solve = (
                supervise(
                    command, {**request, "role": "solve"}, timeout=8, setup_timeout=15
                )
                if args.replay
                else row["solve"]
            )
            checks = {}
            roles = (
                ("series",) if solve.get("formal_series") else ("symbolic", "numeric")
            )
            for role in roles if solve.get("returned") else ():
                checks[role] = supervise(
                    command,
                    {
                        **request,
                        "role": role,
                        "candidate_srepr": solve["candidate_srepr"],
                    },
                    verify_timeout=4,
                    setup_timeout=15,
                )
            out.write(
                json.dumps(
                    {
                        "id": identity,
                        "class": row["class"],
                        "solve": solve,
                        **checks,
                    }
                )
                + "\n"
            )
            out.flush()


if __name__ == "__main__":
    main()
