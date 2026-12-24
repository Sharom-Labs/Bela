"""Zeros that are not written as zeros: nothing may be divided by them."""

import mpmath
import pytest

from sympy_bela.sympy import (
    EmptySet, FiniteSet, I, Matrix, cos, cosh, exp, gamma, gcd, lambdify, lcm, linsolve,
    log, roots, simplify, sin, sinh, solve, solveset, sqrt, symbols, tan,
)

x, y, a, b = symbols("x y a b")

ZEROS = [
    sqrt(2) + sqrt(3) - sqrt(5 + 2 * sqrt(6)),
    log(6) - log(2) - log(3),
    log(12) - 2 * log(2) - log(3),
    sin(y) ** 2 + cos(y) ** 2 - 1,
    cosh(y) ** 2 - sinh(y) ** 2 - 1,
    sin(2 * y) - 2 * sin(y) * cos(y),
    tan(y) - sin(y) / cos(y),
    4**y - 2 ** (2 * y),
    exp(I * y) - cos(y) - I * sin(y),
    gamma(y + 1) - y * gamma(y),
]
each_zero = pytest.mark.parametrize("h", ZEROS, ids=str)


@each_zero
def test_a_singular_matrix_has_no_inverse(h):
    n = Matrix([[h, 1, 2, 3], [h, 2, 4, 7], [0, 1, 1, 5], [0, 2, 5, 9]])
    for method in ("LU", "GE", "ADJ", None):
        with pytest.raises(ValueError):
            n.inv(method) if method else n.inv()
    with pytest.raises(ValueError):
        n.LUsolve(Matrix([1, 2, 3, 4]))
    with pytest.raises(ValueError):
        n.LDLsolve(Matrix([1, 2, 3, 4]))
    with pytest.raises(ValueError):
        n.cramer_solve(Matrix([1, 2, 3, 4]))


@each_zero
def test_another_row_gives_the_pivot(h):
    m = Matrix([[h, 1, 0], [1, 1, 1], [0, 1, 2]])
    rhs = Matrix([1, 2, 3])
    # The same with a plain zero.
    wanted = Matrix([[0, 1, 0], [1, 1, 1], [0, 1, 2]]).LUsolve(rhs)
    for found in (m.LUsolve(rhs), m.inv() * rhs, m.inv("LU") * rhs, m.gauss_jordan_solve(rhs)[0]):
        with mpmath.workdps(30):
            values = lambdify(y, list(found - wanted), "mpmath")(mpmath.mpf(2) / 3)
            assert all(abs(value) < 1e-12 for value in values)


@each_zero
def test_triangular_and_diagonal_systems(h):
    m = Matrix([[h, 0], [0, 1]])
    for solve_by in (m.lower_triangular_solve, m.upper_triangular_solve, m.diagonal_solve):
        with pytest.raises((TypeError, ValueError)):
            solve_by(Matrix([1, 1]))


@each_zero
def test_linear_systems(h):
    assert linsolve([h * a + b - 1, b - 2], a, b) == EmptySet
    assert linsolve([h * a + b - 1, b - 1], a, b) == FiniteSet((a, 1))
    assert solve([h * a + b - 1, b - 2], [a, b]) == []
    assert solve([h * a + b - 1, b - 1], [a, b]) in ({b: 1}, [(a, 1)])


@each_zero
def test_leading_coefficients(h):
    assert solve(h * x**2 + x + 1, x) == [-1]
    assert solveset(h * x**2 + x + 1, x) == FiniteSet(-1)
    assert roots(h * x**3 + x**2 - 1, x) == {1: 1, -1: 1}
    assert simplify(gcd(h * x + x**2 - x, x - 1) - (x - 1)) == 0
    assert (lcm(h * x + x**2 - x, x) - x * (x - 1)).equals(0)


def test_a_residual_that_is_zero_is_consistent():
    m, rhs = Matrix([[1], [1]]), Matrix([log(6), log(2) + log(3)])
    assert m.LUsolve(rhs)[0] == log(6)


def test_numbers_that_are_singular():
    m = Matrix([[1, 2], [2, 4]])
    for solve_by in (m.LDLsolve, m.cramer_solve, m.LUsolve):
        with pytest.raises(ValueError):
            solve_by(Matrix([1, 3]))


def test_a_symbol_is_a_pivot():
    m = Matrix([[a, 1], [1, b]])
    rhs = Matrix([1, 2])
    assert simplify(m * m.LUsolve(rhs) - rhs) == Matrix([0, 0])
    assert simplify(m * m.inv()) == Matrix([[1, 0], [0, 1]])


def test_a_root_is_a_symbol_for_gcd():
    # Documented: without `extension` an algebraic number is a generator.
    assert gcd(x**2 - 2, x - sqrt(2)) == 1
    assert gcd(x**2 - 2, x - sqrt(2), extension=True) == x - sqrt(2)
