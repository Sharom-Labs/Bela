# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0"]
# ///
"""Audit independent checks against altered certified answers."""

import json
import sys
from pathlib import Path

import sympy as S
from cases import Case
from cert import Wrong, check, wire


def mutate(v, delta):
    if isinstance(v, S.Tuple):
        return S.Tuple(mutate(v[0], delta), *v[1:])
    if v in (S.true, S.false):
        return S.Not(v)
    return v + delta


def audit(paths):
    counts = {}
    ops = set()
    for path in paths:
        for line in Path(path).read_text().splitlines():
            row = json.loads(line)
            c = Case(**row["case"])
            ops.add(c.op)
            r = row["sympy_bela"]
            if c.op in counts or r["status"] != "pass":
                continue
            v = wire(r["value"])
            check(c, v)
            mutations = {mutate(v, 1), mutate(v, -1), mutate(v, 2), S.Symbol("invalid")}
            if isinstance(v, S.Tuple):
                mutations.add(S.Tuple(*v[:-1]))
            for w in mutations:
                try:
                    check(c, w)
                except Wrong:
                    pass
                else:
                    raise AssertionError((c, w))
            counts[c.op] = len(mutations)
    if ops != counts.keys():
        raise AssertionError(ops - counts.keys())
    print(json.dumps(counts, sort_keys=True))


if __name__ == "__main__":
    audit(sys.argv[1:])
