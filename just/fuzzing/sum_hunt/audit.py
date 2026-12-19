# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Mutate initials, recurrences, tails and convergence classifications."""

import json
from collections import Counter

import sympy as S
from cases import Case
from cert import check, enclosure


def audit():
    counts = Counter()
    for i in range(1024):
        a, p, c = i % 4 + 1, i % 5 + 2, i + 1
        fs = Case("sum", "harmonic", a, p, c)
        fp = Case("proddo", "ratio", a, p, c)
        n = fs.problem(S)[-1]
        s = c * (S.harmonic(n, p) - S.harmonic(a - 1, p))
        r = (n + c + 1) / S.Integer(a + c)
        tests = [
            ("finite sum", fs, s, s + (1 if i % 2 else n - a + 1)),
            ("finite product", fp, r, r * 2 if i % 2 else r + (n - a + 1)),
            (
                "convergence",
                Case("conv", "harmonic", a, i % 2 + 1, c),
                i % 2 == 1,
                i % 2 == 0,
            ),
            (
                "absolute convergence",
                Case("abs", "alternate", a, i % 2 + 1, c),
                i % 2 == 1,
                i % 2 == 0,
            ),
            (
                "product convergence",
                Case("pconv", "productzero", i % 2 + 1, p, c),
                i % 2 == 1,
                i % 2 == 0,
            ),
        ]
        for label, case in [
            ("sum tail", Case("inf", "hyper" if i % 2 else "harmonic", a, p, c)),
            (
                "product tail",
                Case("infprod", "wallis" if i % 2 else "producttail", a, p, c),
            ),
        ]:
            lo, hi, _ = enclosure(case)
            tests.append((label, case, (lo + hi) / 2, hi + 1 if i % 2 else lo - 1))
        for label, case, good, mutant in tests:
            g, m = check(case, good), check(case, mutant)
            if g[0] not in ("exact", "enclosed") or m[0] != "wrong":
                raise RuntimeError((label, case, g, m))
            counts[label] += 1
    return counts


if __name__ == "__main__":
    print(json.dumps(audit(), sort_keys=True))
