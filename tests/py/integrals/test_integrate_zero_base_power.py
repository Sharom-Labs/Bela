"""A symbolic exponent does not make a zero-base power identically zero."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize(
    "entry",
    [s.integrate, lambda f, x: f.integrate(x), lambda f, x: s.Integral(f, x).doit()],
    ids=["function", "bound-method", "doit"],
)
def test_integrate_zero_base_does_not_fill_in_undefined_values(entry):
    x, y = s.symbols("x y")
    expression = s.sin(y) + y * s.Float("-0.0") ** x
    assert expression.subs({x: -1, y: 1}).has(s.zoo)
    with pytest.raises(NotImplementedError):
        entry(expression, x)


@pytest.mark.parametrize(
    "expression",
    [
        lambda x: 0**x,
        lambda x: s.root(0, x),
        lambda x: 0 ** (x + 1),
        lambda x: 0 ** (1 / x),
    ],
)
def test_integrate_exact_zero_base_reports_unresolved_domain(expression):
    x = s.Symbol("x")
    # These formerly pinned an internal AttributeError from the reference.
    with pytest.raises(NotImplementedError):
        s.integrate(expression(x), x)


def test_integrate_zero_base_with_positive_exponent_preserves_domain():
    x = s.Symbol("x", positive=True)
    expression = s.sin(x) + s.Float(0) ** x
    assert s.integrate(expression, x).diff(x) == expression
