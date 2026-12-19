"""Solving an unevaluated product derivative cannot yield a self-reference."""

import pytest
import sympy_bela.sympy as s


def product_equation():
    i, n, k = s.symbols("i n k")
    p = s.product(2 ** (1 - i) * (2 + 2 ** (-1 + i)), (i, 1, n))
    return s.Eq(k * s.diff(p, n), 0), n


@pytest.mark.parametrize("output", [{}, {"dict": True}, {"set": True}])
def test_product_solve_declines_self_referential_rule(output):
    equation, n = product_equation()
    with pytest.raises(NotImplementedError):
        s.solve(equation, n, **output)


def test_correct_solve_keeps_a_solution_with_an_independent_parameter():
    x, p = s.symbols("x p")
    equation = x**2 + p * x
    values = s.solve(equation, x)
    assert set(values) == {0, -p}
    assert all(equation.subs(x, value) == 0 for value in values)
