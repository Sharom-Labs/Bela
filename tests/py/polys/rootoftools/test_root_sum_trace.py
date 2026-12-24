"""Sums of a rational function over the roots of a polynomial."""

import mpmath
import pytest

from sympy_bela.sympy import Lambda, N, Poly, RootSum, cancel, integrate, symbols

x, y, t = symbols("x y t")


@pytest.mark.parametrize(
    "p, f",
    [
        (t**5 - t - 1, 1 / (x - t)),
        (t**6 + 2 * t + 2, (t + x) / (t**2 + x)),
        (3 * t**5 - 7 * t + 1, t**7 + x),
        (t**4 + y * t + 1, t / (t - x)),
        (t**3 - 2, 1 / (t + 1) ** 2),
    ],
    ids=str,
)
def test_against_the_numerical_roots(p, f):
    value = RootSum(p, Lambda(t, f), x=t)
    assert not value.has(RootSum)
    at = {x: 3, y: 2}
    roots = mpmath.polyroots([int(c) for c in Poly(p.subs(at), t).all_coeffs()], maxsteps=200, extraprec=200)
    expected = sum(complex(N(f.subs(at).subs(t, root))) for root in roots)
    assert abs(complex(N(value.subs(at))) - expected) < 1e-9


@pytest.mark.parametrize("p", [x**5 - x - 1, x**5 + 2 * x + 2, x**6 - x - 1], ids=str)
def test_the_derivative_of_an_antiderivative(p):
    antiderivative = integrate(1 / p, x)
    assert antiderivative.has(RootSum)
    assert cancel(antiderivative.diff(x) - 1 / p) == 0
