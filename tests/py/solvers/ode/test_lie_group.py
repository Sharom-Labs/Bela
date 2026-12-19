"""Lie-group heuristics: infinitesimals maps and checkinfsol result shape."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy.solvers.ode.lie_group import infinitesimals as sympy_infinitesimals
from sympy_bela.sympy.solvers.ode.lie_group import infinitesimals
from sympy_bela.sympy.solvers.ode.ode import checkinfsol


def test_infinitesimal_result_shape():
    x = sympy_bela.Symbol("x")
    f = sympy_bela.Function("f")(x)
    xi = sympy_bela.Function("xi")(x, f)
    eta = sympy_bela.Function("eta")(x, f)
    eq = f.diff(x) - f
    pairs = [{xi: 0, eta: f}, {xi: 0, eta: 1}]
    result = checkinfsol(eq, pairs)
    assert isinstance(result, list)
    assert all(
        isinstance(p, tuple) and type(p[0]) is bool and isinstance(p[1], sympy_bela.Basic)
        for p in result
    )
    assert result[0][0] is True and result[1][0] is False


def test_checkinfsol_declines_if_the_equation_is_not_first_order_in_the_requested_function():
    x = sympy_bela.Symbol("x")
    f = sympy_bela.Function("f")
    fx = f(x)
    pairs = [{sympy_bela.Function("xi")(x, fx): 0, sympy_bela.Function("eta")(x, fx): fx}]
    with pytest.raises(
        NotImplementedError, match="only for first order differential equations"
    ):
        checkinfsol(fx.diff(x) - fx, pairs, func=f(0))


@pytest.mark.parametrize(
    "source",
    ["Derivative(f(x),x)-f(x)", "Derivative(f(x),x)-x", "Derivative(f(x),x)-x*f(x)"],
)
@pytest.mark.parametrize("explicit", [False, True])
def test_infinitesimal_maps(source, explicit):
    expected = sympy_infinitesimals(
        sympy.sympify(source),
        sympy.sympify("f(x)") if explicit else None,
        hint="abaco1_simple",
    )
    actual = infinitesimals(
        sympy_bela.sympify(source),
        sympy_bela.sympify("f(x)") if explicit else None,
        hint="abaco1_simple",
    )
    assert str(actual) == str(expected)
    assert all(len(row) == 2 for row in actual)
