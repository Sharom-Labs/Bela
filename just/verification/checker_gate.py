# /// script
# requires-python = ">=3.12"
# ///
"""Replay a bounded, deterministic slice of reviewed operation-table fixtures."""

import argparse
import json
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

from just.fuzzing._fuzz_checked_grammar import case as structured_case
from just.fuzzing._fuzz_result_check import OPS
from just.fuzzing._fuzz_run import Driver
from just.fuzzing._fuzz_table import encode_case, reviewed
from just.verification.checker_mutations import FULL, audit, failures


def cases(per_operation):
    catalog = reviewed()
    for op in sorted(OPS):
        # Derivative-only general solution, within the exact checker fragment.
        if op == "dsolve":
            yield structured_case(101, 0, [op]) | {
                "desc": [
                    "table",
                    op,
                    0,
                    [
                        ["$s", "E", "Function('f')(x).diff(x)-2*x"],
                        ["$s", "E", "Function('f')(x)"],
                    ],
                    {},
                ]
            }
        # Reviewed cases can be entirely outside a bounded checker fragment.
        yield structured_case(101, 0, [op])
        size = len(catalog[op])
        n = min(size, per_operation)
        for i in range(n):
            index = i * size // n
            args, kwargs = encode_case(op, index)
            yield {
                "kind": "table",
                "op": "@" + op,
                "arg": None,
                "desc": ["table", op, index, args, kwargs],
            }


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--per-operation", type=int, default=12)
    p.add_argument("--timeout", type=float, default=2)
    p.add_argument(
        "--mutation-report", type=Path, help="write the per-kind mutation tally as JSON"
    )
    a = p.parse_args(argv)
    if a.per_operation < 1 or not 0 < a.timeout <= 30:
        p.error("expected a positive sample count and 0 < timeout <= 30")
    counts = {op: Counter() for op in OPS}
    driver = Driver(a.timeout, subject_only=True)
    failed = False
    try:
        for i, c in enumerate(cases(a.per_operation)):
            report = driver.run(i, c, sides=("sympy_bela",))
            verdict = report.get("result_check")
            op = c["op"][1:]
            if isinstance(verdict, dict):
                kind = verdict["kind"]
            else:
                kind = "unavailable"
                if report["sympy_bela"][0] == "ok":
                    failed = True  # a successful producer result bypassed the checker
            counts[op][kind] += 1
            if kind == "refuted" or (
                kind == "unavailable" and report["sympy_bela"][0] == "ok"
            ):
                failed = True
                print(json.dumps({"case": c, **report}), flush=True)
    finally:
        driver.close()
    for op, tally in sorted(counts.items()):
        print(f"{op}: {dict(tally)}", flush=True)
        if not tally["proven-by-exact-check"] and not tally["certified-at-points"]:
            print(f"{op}: no sampled result received a positive check", file=sys.stderr)
            failed = True
    import sympy_bela.sympy as sympy_bela

    mutations, controls, examples = audit(sympy_bela, FULL)
    for failure in failures(mutations, controls, examples, FULL):
        print(failure, file=sys.stderr)
        failed = True
    payload = {"mutations": mutations, "controls": controls, "examples": examples}
    print(
        f"Mutation audit: {sum(sum(c.values()) for row in mutations.values() for c in row.values())} mutants across {len(mutations)} checkers",
        flush=True,
    )
    if a.mutation_report:
        a.mutation_report.write_text(
            json.dumps(payload, indent=2, sort_keys=True) + "\n"
        )
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
