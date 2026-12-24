"""Zeros that are not written as zeros: nothing may be divided by them."""

import mpmath
import pytest

from sympy_bela.sympy import (
    EmptySet, FiniteSet, Float, I, Matrix, Rational, SparseMatrix, acos, asin, atan, cos, cosh, exp, gamma, gcd, lambdify, lcm, linsolve,
    log, pi, roots, simplify, sin, sinh, solve, solveset, sqrt, symbols, tan,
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
# Numbers that are zero. Some of them no rule proves to be zero: then there is
# no answer, rather than one that takes them for a number to divide by.
CONSTANTS = [
    log(6) - log(2) - log(3),
    log(8) - 3 * log(2),
    atan(1) + atan(2) + atan(3) - pi,
    acos(Rational(1, 3)) + asin(Rational(1, 3)) - pi / 2,
    sin(pi / 7) * sin(2 * pi / 7) * sin(3 * pi / 7) - sqrt(7) / 8,
]
each_constant = pytest.mark.parametrize("z", CONSTANTS, ids=str)
each_kind = pytest.mark.parametrize("kind", [Matrix, SparseMatrix])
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


@each_constant
@each_kind
@pytest.mark.parametrize("rows", [
    lambda z: [[z, z], [1, 2]],
    lambda z: [[1, 2], [z, z]],
    lambda z: [[1, 2], [0, z]],
    lambda z: [[z, 1], [z, 2]],
    lambda z: [[z, 0], [0, z]],
    lambda z: [[2, 1], [1, Rational(1, 2) + z]],
    lambda z: [[z, 1, 2, 3], [z, 2, 4, 7], [0, 1, 1, 5], [0, 2, 5, 9]],
])
def test_a_constant_zero_is_not_divided_by(z, kind, rows):
    m = kind(rows(z))
    rhs = Matrix([1, 3, 2, 5][: m.rows])
    for method in (None, "GE", "LU", "ADJ", "QR", "LDL", "CH", "BLOCK"):
        with pytest.raises((TypeError, ValueError)):
            m.inv(method=method)
    for solve_by in (
        m.LUsolve, m.LDLsolve, m.QRsolve, m.cholesky_solve, m.cramer_solve, m.gauss_jordan_solve,
        m.solve,
    ):
        with pytest.raises((TypeError, ValueError)):
            solve_by(rhs)


@each_constant
@each_kind
def test_the_rank_with_a_constant_zero(z, kind):
    for rows, rank in (
        ([[z, z], [1, 2]], 1),
        ([[1, 2], [z, z]], 1),
        ([[z, 1], [z, 2]], 1),
        ([[z, z], [z, z]], 0),
        ([[z]], 0),
        ([[z, 1, 2], [z, 2, 4], [z, 3, 7]], 2),
    ):
        m = kind(rows)
        try:
            found = m.rank()
            assert found == rank
            assert len(m.rref()[1]) == rank
            assert len(m.nullspace()) == m.cols - rank
            assert len(m.columnspace()) == len(m.rowspace()) == rank
        except ValueError:
            # Undecided, which the proven ones are not.
            assert z.equals(0) is None


@each_constant
def test_a_pivot_besides_a_constant_zero(z):
    m = Matrix([[z, 1, 0], [1, 1, 1], [0, 1, 2]])
    rhs = Matrix([1, 2, 3])
    wanted = m.subs(z, 0).LUsolve(rhs)
    assert m.rank() == 3
    for found in (
        m.LUsolve(rhs), m.inv() * rhs, m.inv("LU") * rhs, m.inv("ADJ") * rhs,
        m.gauss_jordan_solve(rhs)[0], m.cramer_solve(rhs),
    ):
        assert all(abs(value) < 1e-12 for value in (found - wanted).evalf(20, chop=True))


@each_constant
def test_a_determinant_with_a_constant_zero(z):
    for rows, value in (
        ([[z, z, 1, 0], [1, 2, 0, 1], [0, 1, 1, 1], [2, 0, 3, 1]], 3),
        ([[z, 1, 1, 0], [z, 2, 0, 1], [z, 1, 1, 1], [z, 0, 3, 1]], 0),
        ([[z, 1, 1, 0], [z, 2, 0, 1], [1, 1, 1, 1], [z, 0, 3, 1]], -5),
    ):
        m = Matrix(rows)
        for method in ("bareiss", "berkowitz", "lu", "bird", "laplace", "domain-ge"):
            assert abs(m.det(method=method).evalf(20, chop=True) - value) < 1e-12, method


@each_constant
def test_decompositions_with_a_constant_zero(z):
    m = Matrix([[z, 1], [1, 1]])
    for decompose in (
        lambda: m.LDLdecomposition(hermitian=False),
        lambda: m.LDLdecomposition(),
        lambda: m.cholesky(hermitian=False),
        lambda: Matrix([[z, 1], [z, 2]]).QRdecomposition(),
        lambda: Matrix([[z, 1], [z, 2]]).LUdecompositionFF(),
    ):
        try:
            parts = decompose()
        except ValueError:
            continue
        for part in parts:
            assert all(abs(value) < 100 for value in part.evalf(20, chop=True))


@each_constant
def test_a_linear_system_with_a_constant_zero(z):
    for system, answer in (
        ([z * x - 1], EmptySet),
        ([z * x - z], FiniteSet((x,))),
        ([z * x + y - 1, y - 2], EmptySet),
        ([z * x + y - 1, x + y - 2], FiniteSet((1, 1))),
    ):
        unknowns = [x] if len(system) == 1 else [x, y]
        try:
            found = linsolve(system, unknowns)
        except ValueError:
            assert z.equals(0) is None
            continue
        # The zero may still be in the terms of the solution.
        assert found.subs(z, 0) == answer or all(
            abs(value) < 1e-12
            for value in (Matrix(found.args[0]) - Matrix(answer.args[0])).evalf(20, chop=True)
        )


@each_constant
def test_a_multiple_of_a_zero_is_not_found_to_differ(z):
    for multiple in (sqrt(2) * z, sqrt(2) * abs(z), sqrt(3) * (exp(z) - 1)):
        assert multiple.equals(0) is not False


@each_constant
@pytest.mark.parametrize("power", [2, 3, -2, Rational(1, 2), Rational(1, 3), I])
def test_a_power_of_a_zero_has_no_correct_digits(z, power):
    value = (((1 + I) * z) ** power).evalf()
    assert all(part._prec == 1 for part in value.atoms(Float))


def test_complex_and_dependent_columns():
    m = Matrix([[1, I], [1, 2]])
    rhs = Matrix([1, 3])
    assert (m * m.QRsolve(rhs) - rhs).expand() == Matrix([0, 0])
    assert (m * m.inv(method="QR")).applyfunc(simplify) == Matrix([[1, 0], [0, 1]])
    tall = Matrix([[1, I], [1, 2], [0, 1]])
    b = Matrix([1, 3, 1])
    found = tall.solve_least_squares(b, method="QR")
    assert (tall.H * (tall * found - b)).applyfunc(simplify) == Matrix([0, 0])
    for singular in (Matrix([[1, 2], [2, 4]]), Matrix([[1, 2], [2, 4], [3, 6]])):
        with pytest.raises(ValueError):
            singular.QRsolve(Matrix([1, 3, 5][: singular.rows]))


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
