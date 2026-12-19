"""Seed 120 case 92: series must not assume sqrt(y**2) == y."""

import pytest
import sympy_bela.sympy as sr


def branch_sensitive_power(x, y):
    return (sr.log(-sr.Rational(7, 3)) + x / 6) ** sr.acosh(sr.sqrt(y**2))


def test_series_declines_an_unproved_square_root_denesting():
    x, y = sr.symbols("x y")
    expression = branch_sensitive_power(x, y)
    with pytest.raises(NotImplementedError):
        sr.series(expression, x, 1, 2)
    with pytest.raises(NotImplementedError):
        expression.series(x, 1, 2)
    assert sr.series(expression.subs(y, -1), x, 1, 2) == 1


@pytest.mark.parametrize("value", [-2, -1, 1, 2])
def test_known_sign_series_commutes_with_parameter_specialization(value):
    x = sr.Symbol("x")
    y = sr.Symbol("y", positive=True) if value > 0 else sr.Symbol("y", negative=True)
    expression = branch_sensitive_power(x, y)
    expanded = sr.series(expression, x, 1, 2).subs(y, value)
    specialized = sr.series(expression.subs(y, value), x, 1, 2)
    # Specializing to ±1 makes the function constant; its direct
    # expansion need not retain the (still valid) symbolic remainder.
    assert expanded.removeO() == specialized.removeO()
