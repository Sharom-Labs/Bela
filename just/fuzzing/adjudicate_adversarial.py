# /// script
# requires-python = ">=3.12"
# ///
"""Attach Arb counterexample leads to saved three-way disagreements."""

import argparse
import hashlib
import json
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

from just.fuzzing import _fuzz_self_check as arb
from just.fuzzing.hunt_adversarial import classify


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledgers", type=Path, nargs="+")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--budget", type=float, default=0.12)
    parser.add_argument("--unique-limit", type=int, default=3000)
    args = parser.parse_args()
    if not 0 < args.budget <= 5 or args.unique_limit < 1:
        parser.error("invalid budget")
    seen = set()
    counts = Counter()
    with args.out.open("w", encoding="utf-8") as sink:
        for ledger in args.ledgers:
            with ledger.open(encoding="utf-8") as source:
                for line in source:
                    row = json.loads(line)
                    case = row["case"]
                    b = row["backends"]
                    op = case.get("slice", case["op"].removeprefix("@"))
                    if classify(
                        op, b
                    ) != "unresolved-value-or-form" or not arb.candidate(case):
                        continue
                    inputs = {k: case[k] for k in ("kind", "op", "desc", "arg")}
                    vals = [b[k]["value"] for k in ("native", "dialect", "reference")]
                    key = hashlib.sha256(
                        json.dumps([inputs, vals], sort_keys=True).encode()
                    ).digest()
                    if key in seen:
                        continue
                    if len(seen) >= args.unique_limit:
                        print(dict(counts), flush=True)
                        return
                    seen.add(key)
                    first = arb.run(
                        case, {"sympy_bela": vals[0], "sympy": vals[2]}, budget=args.budget
                    )
                    dialect = (
                        first.get("sympy_bela")
                        if vals[0] == vals[1]
                        else arb.run(case, {"sympy_bela": vals[1]}, budget=args.budget).get(
                            "sympy_bela"
                        )
                    )
                    certificates = {
                        "native": first.get("sympy_bela"),
                        "reference": first.get("sympy"),
                        "dialect": dialect,
                    }
                    for side, certificate in certificates.items():
                        if certificate and certificate.get("status") == "wrong":
                            counts[f"{case['op']}/{side}/lead"] += 1
                    counts["examined"] += 1
                    # Sample agreement alone is not a positive equivalence verdict.
                    sink.write(
                        json.dumps(
                            {"case": case, "certificates": certificates, "backends": b}
                        )
                        + "\n"
                    )
                    sink.flush()
    print(dict(counts), flush=True)


if __name__ == "__main__":
    main()
