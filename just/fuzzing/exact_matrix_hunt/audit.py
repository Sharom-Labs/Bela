"""Mutate certified outputs, not inputs or the expected mathematical identities."""

import argparse
import json
from collections import Counter
from pathlib import Path

from cases import Case
from cert import Wrong, check, read, wire


def mutate(op, v):
    if op in ("det", "rank"):
        return v + 1
    if op in ("eigenvals", "eigenvects"):
        if op == "eigenvals":
            v[next(iter(v))] += 1
        else:
            v[0][1] += 1
        return v
    if op == "charpoly":
        v[-1] += 1
        return v
    if op in ("nullspace", "columnspace"):
        return [*v, v[0]] if v else None
    if op == "smith":
        v[1][1][0, 0] += 1
    elif op in ("jordan_form", "diagonalize"):
        v[1][0, 0] += 1
    elif op in ("rref", "LUdecomposition", "LDLdecomposition", "gauss_jordan_solve"):
        v[0][0, 0] += 1
    else:
        v[0, 0] += 1
    return v


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("replay", type=Path)
    p.add_argument("--per-operation", type=int, default=6)
    args = p.parse_args()
    rejected = Counter()
    for row in map(json.loads, args.replay.read_text().splitlines()):
        c = Case(**row["case"])
        out = row.get("sympy_bela", {})
        if out.get("status") != "pass" or rejected[c.op] >= args.per_operation:
            continue
        raw = out["value"]
        check(c, raw)
        mutant = mutate(c.op, read(raw))
        if mutant is None:
            continue
        try:
            check(c, wire(mutant))
        except Wrong:
            rejected[c.op] += 1
        else:
            raise SystemExit(f"undetected mutation: {c}")
    if len(rejected) != 19 or set(rejected.values()) != {args.per_operation}:
        raise SystemExit(f"incomplete audit: {rejected}")
    print(json.dumps(rejected, sort_keys=True))


if __name__ == "__main__":
    main()
