"""Definite integrals whose conditions or infinite parts are costly to place."""

import pytest
import sympy_bela.sympy as sm

x, p = sm.Symbol("x"), sm.Symbol("p", positive=True)


@pytest.mark.parametrize(
    "limits, value",
    [((0, 1), 0.0583043797387956), ((1, 2), 0.008341683488)],
)
def test_zeros_without_radicals_stay_out_of_the_conditions(limits, value):
    found = sm.integrate(1 / ((1 + x**2) * (p + x) ** 3), (x, *limits))
    assert abs(sm.N(found.subs(p, 2)) - value) < 1e-9


def test_an_undecided_infinite_part_keeps_the_integral():
    integral = sm.integrate(sm.log(x) ** 2 / (2 * x + 1), (x, -sm.oo, -1))
    assert integral.has(sm.Integral)


@pytest.mark.parametrize(
    "integrand, limits, value",
    [
        (x * sm.atan(1 / x) - 1, (-sm.oo, sm.oo), -sm.pi / 2),
        (x * sm.atan(1 / x) - 1, (0, sm.oo), -sm.pi / 4),
        (sm.atan(1 / x) / (1 + x**2), (-sm.oo, sm.oo), 0),
        (sm.atan(1 / x) / (1 + x**2), (-1, sm.oo), 0 + sm.pi**2 / 8 - 3 * sm.pi**2 / 32),
    ],
)
def test_an_argument_with_a_pole_is_real_on_the_line(integrand, limits, value):
    found = sm.integrate(integrand, (x, *limits))
    assert sm.simplify(found - value) == 0
