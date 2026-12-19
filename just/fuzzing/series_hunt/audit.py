# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""A positive control accompanies every deliberate wrong-answer mutation."""

import json
from collections import Counter
from math import factorial

import sympy as s
from cases import Case
from cert import Wrong, check


def main():
    tally = Counter()
    x = s.Symbol("x")

    def reject(c, clean, mutant, tag):
        check(c, clean)
        try:
            check(c, mutant)
        except Wrong:
            tally[tag] += 1
        else:
            raise AssertionError((c, mutant))

    for n in range(2, 8):
        for a in range(1, 5):
            t = x - a
            p = sum((a * t) ** k / s.Integer(factorial(k)) for k in range(n))
            o = s.Order(t**n, (x, a))
            for side in ("+", "-"):
                c = Case("series", "analytic", f"exp({a}*(x-{a}))", str(a), side, n)
                reject(c, p + o, p + t ** (n - 1) + o, "last analytic coefficient")
                reject(c, p + o, p + s.Order(t ** (n - 1), (x, a)), "weakened Order")
                c = Case(
                    "nseries",
                    "directional",
                    f"Abs(x-{a})*exp({a}*(x-{a}))",
                    str(a),
                    side,
                    n,
                )
                q = (
                    sum((a * t) ** k / s.Integer(factorial(k)) for k in range(n - 1))
                    * t
                )
                sign = 1 if side == "+" else -1
                reject(c, sign * q + o, -sign * q + o, "wrong side")
            c = Case("residue", "laurent", f"exp({a}*x)/x**{n}", shift=n)
            res = s.Rational(a ** (n - 1), factorial(n - 1))
            reject(c, res, res + 1, "residue coefficient")
            c = Case(
                "limit_seq", "sequence", f"x*sin({a}/x)", "oo", "-", expected=str(a)
            )
            reject(c, s.Integer(a), s.Integer(a + 1), "sequence limit")
        c = Case("series", "Ei", "x*exp(-x)*Ei(x)", "oo", "-", n)
        p = sum(s.Integer(factorial(k)) / x**k for k in range(n))
        o = s.Order(x**-n, (x, s.oo))
        reject(c, p + o, p - 1 + o, "lost dominant Ei term")
    print(json.dumps(tally, sort_keys=True))


if __name__ == "__main__":
    main()
