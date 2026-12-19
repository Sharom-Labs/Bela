"""series(x**a*f(x)) with a symbolic exponent of unknown sign must not
drop terms (it returned a bare O(x**n)).

Either the series declines (NotImplementedError) or, for every numeric
value of a, its truncation matches mpmath at small x up to the stated
order.
"""

import mpmath
import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
a = s.Symbol("a")

CASES = [
    ("x**a*exp(x)", 2, lambda t, v: t**v * mpmath.exp(t)),
    ("x**a*(1 + x)", 2, lambda t, v: t**v * (1 + t)),
    ("x**a*sin(x)", 3, lambda t, v: t**v * mpmath.sin(t)),
    ("x**(a + 1)*exp(x)", 2, lambda t, v: t ** (v + 1) * mpmath.exp(t)),
]

A_VALUES = [s.Rational(-3, 2), s.Rational(1, 3), s.Rational(5, 2)]


@pytest.mark.parametrize("expr, n, num", CASES)
def test_symbolic_exponent_series_keeps_terms(expr, n, num):
    try:
        r = s.series(s.sympify(expr), x, 0, n)
    except NotImplementedError:
        return
    exact = r.removeO()
    assert exact != 0, r
    for v in A_VALUES:
        with mpmath.workdps(30):
            t = mpmath.mpf(10) ** -4
            got = mpmath.mpf(
                str(s.N(exact.subs(a, v).subs(x, s.Rational(1, 10**4)), 30))
            )
            want = num(t, mpmath.mpf(v.p) / v.q)
            # remainder bound: O(x**n) when the order is absolute, and at
            # worst x**(v + n) relative to the x**a factor
            bound = 10 * t ** min(n, float(v) + n)
            assert abs(got - want) <= bound, (v, r)
