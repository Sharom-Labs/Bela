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
    assert not any(e.has(sp.oo, sp.zoo, sp.nan) for e, _ in value.args)
    assert value.subs(end, 0) == 0
    for number in (2, -3):
        expected = sp.Integral(integrand.subs(end, number), (r, 0, number)).evalf()
        assert abs(sp.N(value.subs(end, number)) - expected) < 1e-9
