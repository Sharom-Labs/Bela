# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Mutate certified expressions, including Piecewise branch selection."""

import json
import sys
from pathlib import Path

import sympy as S
from cases import Case
from cert import Wrong, check, wire


def main(paths):
    counts = {}
    for path in paths:
        for line in Path(path).read_text().splitlines():
            row = json.loads(line)
            c = Case(**row["case"])
            record = row["sympy_bela"]
            if c.op in counts or record["status"] != "pass":
                continue
            v = wire(record["value"])
            check(c, v)
            mutations = [v + S.Rational(1, 128), v - S.Rational(1, 128), v + S.I / 64]
            if c.op == "ei_li":
                # A false branch guard makes an incorrect fallback reachable.
                mutations.append(S.Piecewise((v, S.false), (v + 1, S.true)))
            if c.op.endswith(":cdf"):
                mutations.append(v + 2)
            counts[c.op] = 0
            for mutant in mutations:
                try:
                    check(c, mutant)
                except Wrong:
                    counts[c.op] += 1
                else:
                    raise AssertionError((c, mutant))
    print(json.dumps(counts, sort_keys=True))


if __name__ == "__main__":
    main(sys.argv[1:])
