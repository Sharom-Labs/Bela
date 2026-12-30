"""TR15 and TR16 (`1/sin(x)**2` to `1 + cot(x)**2`) next to TR5 and TR6."""

import pytest

import sympy_bela.sympy as s
from sympy_bela.sympy.simplify.fu import TR5, TR6, TR15, TR16

x = s.symbols("x")
MANY = s.symbols("y:14")


@pytest.mark.parametrize(("rule", "f", "g"), [(TR15, s.sin, s.cot), (TR16, s.cos, s.tan)])
def test_squares_inside_the_argument_stay(rule, f, g):
    inside = f(x) ** 2
    assert rule(1 / f(inside) ** 2) == 1 + g(inside) ** 2


@pytest.mark.parametrize(
    ("inverse", "rule", "f", "g"), [(TR15, TR5, s.sin, s.cos), (TR16, TR6, s.cos, s.sin)]
)
def test_the_rules_for_squares_and_inverse_squares_stay_apart(inverse, rule, f, g):
    """Large enough for results to be kept from one call to the next."""
    e = s.Add(*[s.exp(f(v) ** 2 + v) for v in MANY])
    inverse(1 / f(e) ** 2)
    assert rule(e) == s.Add(*[s.exp(1 - g(v) ** 2 + v) for v in MANY])


@pytest.mark.parametrize(("f", "g"), [(s.sin, s.cos), (s.cos, s.sin)])
def test_simplify_with_powers_inside_the_argument(f, g):
    inside = f(x) ** 4
    e = g(inside) / f(inside) + f(inside) ** -4
    assert abs((s.simplify(e) - e).evalf(30, subs={x: s.Rational(1, 3)})) < 1e-20
