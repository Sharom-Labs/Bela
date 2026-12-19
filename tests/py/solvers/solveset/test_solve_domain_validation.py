"""Adopt SymPy master #30567/#30775: a zero factor is not enough at a pole."""

import pytest
import sympy_bela.sympy as S


@pytest.mark.parametrize(
    "expression,expected",
    [
        ("x/log(x)", []),
        ("x**2/log(x)**2", []),
        ("(x-1)/log(x-1)", []),
        ("(x+1)/log(x+1)", []),
        ("(x*x-1)/log(x-1)", [-1]),
        ("x/(x-2)", [0]),
        ("x*log(x)", [1]),
        ("x*(x-1)*log(x)", [1]),
        ("x*x*log(x)", [1]),
        ("x*log(x-1)", [0, 2]),
    ],
)
def test_candidates_must_be_in_the_original_expression_domain(expression, expected):
    x = S.Symbol("x")
    equation = eval(expression, {"x": x, "log": S.log})
    assert S.solve(equation, x) == expected


@pytest.mark.parametrize(
    "expression,expected", [("x/log(x)", [0]), ("x*log(x)", [0, 1])]
)
def test_unchecked_solve_still_returns_formal_factor_roots(expression, expected):
    x = S.Symbol("x")
    assert S.solve(eval(expression, {"x": x, "log": S.log}), x, check=False) == expected


def test_inactive_piecewise_infinity_does_not_remove_valid_roots():
    x = S.Symbol("x")
    factor = S.Piecewise((x - 1, x > 0), (S.oo, True))
    assert S.solve((x - 2) * factor, x) == [1, 2]


def test_unknown_parameter_finiteness_is_not_ground_for_rejection():
    x, a = S.symbols("x a")
    assert S.solve(x * S.log(a), x) == [0]
    assert S.solve(x * S.log(a * x), x) == [1 / a]
