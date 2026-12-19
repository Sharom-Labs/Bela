# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Deterministic positive controls and blinded-equivalent output mutations."""

import json
from collections import Counter

import sympy as S
from facts import fact_check, refine_check
from region import X, check


def audit(n=1024):
    counts = Counter()

    def test(kind, good, mutant):
        if good[0] != "exact" or mutant[0] != "wrong":
            raise RuntimeError((kind, good, mutant))
        counts[kind] += 1

    for k in range(n):
        a = S.Rational(k + 1, 31)
        z = S.S.Zero
        # A separating ball, a constant proof, or a real sign proof.
        fact, expr, domain, expected = (
            ("positive", X + a, "positive", True),
            ("nonzero", X**2, "imaginary", True),
            ("real", S.sqrt(-a), "real", False),
            ("finite", S.log(X * a, evaluate=False), "nonzero", True),
            ("integer", a + S.Rational(1, 2), "real", False),
            ("zero", S.Mul(0, X + a, evaluate=False), "real", True),
            ("rational", a, "real", True),
            ("negative", X - a, "negative", True),
        )[k % 8]
        test(
            "fact",
            fact_check(expr, fact, domain, expected),
            fact_check(expr, fact, domain, not expected),
        )
        expr, result, mutant, domain = (
            (S.Abs(X + a), X + a, -X - a, "positive"),
            (S.sign(X - a), -S.S.One, S.S.One, "negative"),
            (S.sqrt(X**2), -X, X, "negative"),
            (S.Piecewise((X + a, X < 0), (X - a, True)), X + a, X - a, "negative"),
        )[k % 4]
        test(
            "refine",
            refine_check(expr, result, domain),
            refine_check(expr, mutant, domain),
        )
        # Rotate inclusion/exclusion at a pole, an irrational zero, and an open cell.
        if k % 3 == 0:
            f = S.Mul(X - a, S.Pow(X - a, -1, evaluate=False), evaluate=False)
            src = ("rel", ">", f, z)
            result = ("diff", ("const", True), ("points", a))
            mutant = ("const", True)
        elif k % 3 == 1:
            # Shift an irrational quadratic boundary; the correct algebraic
            # endpoint is isolated in exactly the same partition as the polynomial.
            end = a + S.sqrt(2)
            src = ("and", ("rel", ">=", (X - a) ** 2 - 2, z), ("rel", ">", X, a))
            result = ("interval", end, S.oo, False, True)
            mutant = ("interval", end, S.oo, True, True)
        else:
            src = ("rel", ">", X, a)
            result = ("interval", a, S.oo, True, True)
            mutant = ("interval", a + 1, S.oo, True, True)
        test("inequality", check(src, result), check(src, mutant))
        # Mutate a point that belongs to, or is missing from, touching intervals.
        left = ("interval", a - 1, a, False, k % 2 == 0)
        right = ("interval", a, a + 1, True, False)
        src = ("or", left, right)
        joined = ("interval", a - 1, a + 1, False, False)
        punctured = ("diff", joined, ("points", a))
        result, mutant = (punctured, joined) if k % 2 == 0 else (joined, punctured)
        test("set", check(src, result), check(src, mutant))
    return counts


if __name__ == "__main__":
    print(json.dumps(audit(), sort_keys=True))
