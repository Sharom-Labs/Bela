"""Gruntz must not assume that a function grows like its argument.

`mrv(f(g)) = mrv(g)` is only sound when f has an expansion in g's
comparability class. Shi/Chi at +oo now go through Ei's tractable form;
heads without a known expansion (airybi, polylog of exp, hyper) must
decline (unevaluated Limit or NotImplementedError), never return 0.
Each expected value is checked against mpmath at large x.
"""

import mpmath
import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")

# expression, exact limit at oo, mpmath function of x (mp.mpf)
SHI_CHI = [
    (
        "x*exp(-x)*Shi(x)",
        s.Rational(1, 2),
        lambda t: t * mpmath.exp(-t) * mpmath.shi(t),
    ),
    (
        "x*exp(-x)*Chi(x)",
        s.Rational(1, 2),
        lambda t: t * mpmath.exp(-t) * mpmath.chi(t),
    ),
    ("x**2*exp(-x)*Shi(x)", s.oo, lambda t: t**2 * mpmath.exp(-t) * mpmath.shi(t)),
    ("Shi(x) - exp(x)/(2*x)", s.oo, lambda t: mpmath.shi(t) - mpmath.exp(t) / (2 * t)),
]


@pytest.mark.parametrize("expr, value, num", SHI_CHI)
def test_shi_chi_limits_at_infinity(expr, value, num):
    with mpmath.workdps(30):
        big = num(mpmath.mpf(10) ** 4)
        bigger = num(mpmath.mpf(10) ** 5)
        if value == s.oo:
            assert bigger > big > 10
        else:
            assert abs(bigger - mpmath.mpf(1) / 2) < 1e-4
    assert s.limit(s.sympify(expr), x, s.oo) == value


def _limit_or_decline(expr):
    try:
        return s.limit(s.sympify(expr), x, s.oo)
    except NotImplementedError:
        return None


# expression, exact limit at oo, mpmath value at x = 50 (sanity of the truth)
UNTAMED = [
    ("airybi(x)*exp(-x)", s.oo, lambda t: mpmath.airybi(t) * mpmath.exp(-t)),
    (
        "polylog(2, -exp(x))/x**2",
        s.Rational(-1, 2),
        lambda t: mpmath.polylog(2, -mpmath.exp(t)) / t**2,
    ),
    (
        "hyper([1], [2], x)*x*exp(-x)",
        1,
        lambda t: mpmath.hyp1f1(1, 2, t) * t * mpmath.exp(-t),
    ),
]


@pytest.mark.parametrize("expr, value, num", UNTAMED)
def test_untamed_heads_are_right_or_declined(expr, value, num):
    with mpmath.workdps(30):
        v = num(mpmath.mpf(200))
        if value == s.oo:
            assert v > 10**10
        else:
            assert abs(v - mpmath.mpf(float(value))) < 0.05
    r = _limit_or_decline(expr)
    assert r is None or isinstance(r, s.Limit) or r == value, r
