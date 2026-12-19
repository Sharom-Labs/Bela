# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0"]
# ///
"""Audit independently chosen mutations; every clean input must pass first."""

import json
from collections import Counter

import sympy as S
from cases import Case
from cert import Wrong, check, wire


def main():
    x, y = S.symbols("x y")
    tally = Counter()

    def reject(c, good, bad, label):
        check(c, wire(S, good))
        try:
            check(c, wire(S, bad))
        except Wrong:
            tally[label] += 1
        else:
            raise AssertionError((c, bad, label))

    for i in range(1, 25):
        a, b = x - i, x + i + 1
        for op in ("factor_list", "sqf_list"):
            c = Case(op, str(a * b), domain="QQ")
            good = [1, [(a * b, 1)]] if op == "sqf_list" else [1, [(a, 1), (b, 1)]]
            reject(c, good, [2, good[1]], "wrong factor unit")
        reject(
            Case("factor_list", str(a * b)),
            [1, [(a, 1), (b, 1)]],
            [1, [(a * b, 1)]],
            "reducible factor",
        )
        reject(
            Case("sqf_list", str((a * b) ** 2)),
            [1, [(a * b, 2)]],
            [1, [((a * b) ** 2, 1)]],
            "repeated square-free block",
        )
        for op in ("div", "pdiv"):
            reject(
                Case(op, str(a * b + 1), str(a)),
                [b, 1],
                [b + 1, 1 - a],
                "reducible quotient-preserving remainder",
            )
        reject(
            Case("cofactors", str(a * b), str(a), "QQ"),
            [a, b, 1],
            [1, a * b, a],
            "nonmaximal common divisor",
        )
        reject(
            Case("cofactors", str(a * b), str(a), "QQ"),
            [a, b, 1],
            [a, b + 1, 1],
            "wrong cofactor",
        )
        reject(Case("resultant", "x", f"x**3+{i}"), i, -i, "resultant sign")
        reject(Case("discriminant", f"x**2-{i}"), 4 * i, -4 * i, "discriminant sign")
        reject(
            Case("subresultants", f"x**3+{i}", "x"),
            [x**3 + i, x, -i],
            [x**3 + i, x, i],
            "Sylvester minor sign",
        )
        reject(
            Case("count_roots", str(a * b), extra=(str(i), str(i))),
            1,
            0,
            "closed endpoint count",
        )
        reject(
            Case("roots", str(a**2 * b)),
            [(i, 2), (-i - 1, 1)],
            [(i, 1), (-i - 1, 2)],
            "wrong multiplicity",
        )
        reject(
            Case("real_roots", str(a * b)),
            [-i - 1, i],
            [-i - 1, i + 1],
            "false real root",
        )
        reject(Case("nroots", str(a * b)), [-i - 1, i], [-i - 1, i + 1], "false disk")
        reject(Case("nroots", str(a * b)), [-i - 1, i], [i, i], "duplicated disk")
        c = Case("groebner", f"x-{i}+x*y**2", "y**2", "QQ", "x y", (f"x-{i}", "y**2"))
        reject(c, [x - i, y**2], [x - i, y], "larger ideal")
        reject(c, [x - i, y**2], [x - i, y**2, y**3], "nonreduced basis")
    print(json.dumps(tally, sort_keys=True))


if __name__ == "__main__":
    main()
