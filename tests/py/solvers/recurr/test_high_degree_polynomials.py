"""Recurrences whose polynomial solutions have a higher degree than the order
(SymPy returns 0 for some of them)."""

import pytest
from sympy_bela.sympy import (
    Function,
    Rational,
    Symbol,
    cancel,
    rsolve,
    rsolve_poly,
    rsolve_ratio,
    symbols,
)

n = Symbol("n", integer=True)
f = Function("f")


@pytest.mark.parametrize(
    "equation",
    [
        (n + 1) * f(n + 1) - (n + 3) * f(n),
        (n + 1) * f(n + 1) - (n + 4) * f(n),
        (n + 2) * f(n + 1) - (n + 4) * f(n),
        n * f(n + 1) - (n + 2) * f(n),
        (n + 1) * f(n + 1) - (n + 9) * f(n),
        (2 * n + 1) * f(n + 1) - (2 * n + 7) * f(n),
    ],
)
def test_first_order(equation):
    solution = rsolve(equation, f(n))
    assert solution.free_symbols - {n}
    residual = equation.subs({f(n + 1): solution.subs(n, n + 1), f(n): solution})
    assert abs(residual.subs(n, 3).subs(Symbol("C0"), 1).evalf()) < 1e-10
    # The initial value decides the solution.
    fitted = rsolve(equation, f(n), {f(1): 5})
    assert fitted.subs(n, 1) == 5 and fitted.free_symbols == {n}


def test_inhomogeneous():
    # n**5 solves it, and so do the solutions of the homogeneous equation.
    rhs = ((n + 1) * (n + 1) ** 5 - (n + 3) * n**5).expand()
    solution, constants = rsolve_poly([-(n + 3), n + 1], rhs, n, symbols=True)
    assert len(constants) == 1
    residual = (n + 1) * solution.subs(n, n + 1) - (n + 3) * solution - rhs
    assert residual.expand() == 0


def test_rational_solutions():
    solution, constants = rsolve_ratio([-n, n + 2], n, n, symbols=True)
    assert len(constants) == 1
    residual = (n + 2) * solution.subs(n, n + 1) - n * solution - n
    assert cancel(residual) == 0
    solution, constants = rsolve_poly([-n - 4, n], 0, n, symbols=True)
    assert len(constants) == 1
    assert (n * solution.subs(n, n + 1) - (n + 4) * solution).expand() == 0


def test_symbolic_coefficients():
    a = symbols("a")
    p = 3 * n**4 + a * n + Rational(1, 2)
    solution, constants = rsolve_poly([-1, 1], (p.subs(n, n + 1) - p).expand(), n, symbols=True)
    assert len(constants) == 1
    assert (solution - p).expand().free_symbols <= {constants[0]}


def test_zero_is_not_the_general_solution():
    assert rsolve(f(n + 2) - f(n + 1) - n * f(n), f(n)) is None
