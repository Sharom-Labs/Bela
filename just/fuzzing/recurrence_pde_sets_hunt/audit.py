# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0"]
# ///
"""Exercise each certificate with targeted wrong answers."""

import json
import sys
from collections import Counter
from pathlib import Path

import sympy as S
from cases import Case
from cert import Wrong, check, wire


def mutations(case, v):
    if v is None:
        return [S.Integer(0), S.Symbol("n"), S.Symbol("C0")]
    if isinstance(v, S.Tuple):
        if case.op.startswith("pde:"):
            return [S.Tuple(S.Not(v[0]), v[1]), S.Tuple(v[0], v[1] + 1), S.Tuple(v[0])]
        return [
            S.Tuple(*(S.Not(x) if i == j else x for i, x in enumerate(v)))
            for j in range(len(v))
        ] + [S.Tuple(*v[:-1])]
    if isinstance(v, S.Equality):
        return [
            S.Eq(v.lhs, v.rhs + 1),
            S.Eq(v.lhs, 0),
            S.Eq(v.lhs, v.rhs.subs(S.Symbol("y"), S.Symbol("y") + S.Symbol("x"))),
        ]
    if v in (S.true, S.false):
        return [S.Not(v), S.Symbol("unknown")]
    if case.op.startswith("rec:"):
        n = S.Symbol("n")
        cs = sorted(v.free_symbols - {n}, key=str)
        result = [v + n**3, v + n**4, S.Symbol("invalid")]
        if cs:
            result.append(v.subs(cs[0], 0))
        if len(cs) == 2:
            # Preserve the ODE-like residual and constant count while collapsing rank.
            result.append(v.subs(cs[1], cs[0]).subs(cs[0], sum(cs)))
        if case.op == "rec:init":
            a = case.args[0]
            result.append(v + a**n)  # Same residual, incorrect initial conditions.
        return result
    return [v + 1, v - 1, S.Symbol("invalid")]


def main(path):
    counts = Counter()
    seen = set()
    for line in Path(path).read_text().splitlines():
        row = json.loads(line)
        case = Case(**row["case"])
        got = row["sympy_bela"]
        assert got["status"] == "pass", row
        v = wire(got["value"])
        check(case, v)
        # Mutate every row, including all interval endpoint combinations.
        for candidate in set(mutations(case, v)):
            assert candidate != v, (case, candidate)
            try:
                check(case, candidate)
            except Wrong:
                counts[case.op] += 1
            else:
                raise AssertionError((case, candidate))
        seen.add(case.op)
    assert seen == counts.keys()
    print(json.dumps(counts, sort_keys=True))


if __name__ == "__main__":
    main(sys.argv[1])
