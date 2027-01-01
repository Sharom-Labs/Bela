"""Definite integrals to an end that the integrand also depends on."""

import pytest
import sympy_bela.sympy as sp

r, end = sp.symbols("r R")


@pytest.mark.parametrize(
    "integrand",
    [
        sp.sqrt(end**2 - r**2),
        r**2 * sp.sqrt(end**2 - r**2),
        r**2 * (end**2 - r**2) ** 0.5,
        1 / sp.sqrt(end**2 - r**2),
    ],
)
def test_an_end_that_makes_the_interval_a_point(integrand):
    value = sp.integrate(integrand, (r, 0, end))
    assert not value.has(sp.oo, sp.zoo, sp.nan)
    assert value.subs(end, 0) == 0
    for number in (2, -3):
        expected = sp.Integral(integrand.subs(end, number), (r, 0, number)).evalf()
        assert abs(sp.N(value.subs(end, number)) - expected) < 1e-9


@pytest.mark.parametrize("scale,power", [(1, 2), (2, 4)])
@pytest.mark.parametrize("assumptions", [{}, {"positive": True}])
def test_symbolic_tail_preserves_the_interior_logarithmic_pole(
    scale, power, assumptions
):
    x = sp.Symbol("x")
    a = sp.Symbol("a", **assumptions)
    integrand = 1 / (x * sp.log(scale * x) ** power)
    value = sp.integrate(integrand, (x, a, sp.oo))
    assert value.subs(a, sp.Rational(1, 2 * scale)) == sp.oo
    assert value.subs(a, sp.Rational(1, scale)) == sp.oo
    regular = value.subs(a, sp.Rational(2, scale))
    assert sp.simplify(regular * (power - 1) * sp.log(2) ** (power - 1)) == 1
