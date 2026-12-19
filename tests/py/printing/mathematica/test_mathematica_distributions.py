"""Distribution orders and zero conventions are not extra target coordinates."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("at_zero", [s.S.Half, s.S.Zero, s.S.One, s.Rational(2, 3)])
def test_heaviside_retains_zero_value(at_zero):
    x = s.Symbol("x", real=True)
    value = s.Heaviside(x, at_zero)
    assert (
        s.mathematica_code(value)
        == f"Piecewise[{{{{{at_zero}, x == 0}}}}, HeavisideTheta[x]]"
    )
    assert value.subs(x, 0) == at_zero
    assert value.subs(x, -1) == 0
    assert value.subs(x, 1) == 1
    assert (
        s.mathematica_code(value, user_functions={"Heaviside": "CustomStep"})
        == f"CustomStep[x, {at_zero}]"
    )


def test_default_and_symbolic_zero_values():
    x, h = s.symbols("x h", real=True)
    assert (
        s.mathematica_code(s.Heaviside(x))
        == "Piecewise[{{1/2, x == 0}}, HeavisideTheta[x]]"
    )
    assert (
        s.mathematica_code(s.Heaviside(x, h))
        == "Piecewise[{{h, x == 0}}, HeavisideTheta[x]]"
    )
    assert (
        s.mathematica_code(s.Heaviside(x + 1))
        == "Piecewise[{{1/2, x + 1 == 0}}, HeavisideTheta[x + 1]]"
    )


@pytest.mark.parametrize("order", [0, 1, 2, 3, 17])
def test_delta_order_is_a_derivative_not_a_coordinate(order):
    x = s.Symbol("x", real=True)
    value = s.DiracDelta(x, order, evaluate=False)
    expected = "DiracDelta[x]" if order == 0 else f"Derivative[{order}][DiracDelta][x]"
    assert s.mathematica_code(value) == expected
    if order:
        assert s.DiracDelta(x).diff(x, order) == s.DiracDelta(x, order)
    # Nondefault user names still receive the supplied original arguments.
    assert (
        s.mathematica_code(value, user_functions={"DiracDelta": "CustomDelta"})
        == f"CustomDelta[x, {order}]"
    )


def test_delta_shift_and_matrix_recursion():
    x = s.Symbol("x", real=True)
    value = s.Matrix([[s.DiracDelta(x + 1, 2), s.Heaviside(x, 0)]])
    assert (
        s.mathematica_code(value)
        == "{{Derivative[2][DiracDelta][x + 1], Piecewise[{{0, x == 0}}, HeavisideTheta[x]]}}"
    )
