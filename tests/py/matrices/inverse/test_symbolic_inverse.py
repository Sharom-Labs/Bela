"""Exact symbolic inversion, including cancellation of planted factors."""

import pytest
from hypothesis import given, settings, strategies as st

from sympy_bela.sympy import Matrix, cancel, expand, eye, gcd, symbols


@pytest.mark.parametrize("family", ["generic", "gram", "planted"])
@settings(max_examples=5, deadline=None)
@given(st.lists(st.integers(-2, 2), min_size=9, max_size=9))
def test_symbolic_inverse_is_reduced_and_inverts(family, coefficients):
    x, y, z = symbols("x y z")
    # At zero the generic matrix is strictly diagonally dominant, so its
    # determinant is not identically zero. The Gram case is then nonsingular.
    generic = Matrix(3, 3, [
        (x, y, z)[(i + 2*j) % 3] + coefficients[3*i+j] + (8 if i == j else 0)
        for i in range(3) for j in range(3)
    ])
    if family == "gram":
        matrix = (generic.T * generic).applyfunc(expand)
    elif family == "planted":
        matrix = generic.copy()
        for j in range(3):
            matrix[0, j] = expand((2*x + y - z + 1) * matrix[0, j])
    else:
        matrix = generic

    inverse = matrix.inv()
    assert matrix.inv(method="GE") == inverse
    assert (matrix * inverse).applyfunc(cancel) == eye(3)
    for entry in inverse:
        numerator, denominator = entry.as_numer_denom()
        assert abs(gcd(numerator, denominator)) == 1


def test_sparse_polynomial_ldl_inverse_does_not_expand_the_gram_system():
    from time import perf_counter

    import sympy_bela.sympy as s

    x = s.Symbol("x")
    a, b = x + 1, 1 - x
    matrix = s.SparseMatrix([[a, b, 0, 0], [b, a, 0, a], [0, b, a, 0], [0, 0, 0, a]])
    start = perf_counter()
    inverse = matrix.inv(method="LDL")
    assert perf_counter() - start < 1
    # Check both sides over the polynomial fraction field. x is deliberately
    # not assumed real: forming the Gram system inserts conjugate(x).
    for product in (matrix * inverse, inverse * matrix):
        assert (product - s.eye(4)).applyfunc(s.cancel) == s.zeros(4)
    point = {x: 2 + s.I}
    residual = inverse.xreplace(point) * matrix.xreplace(point) - s.eye(4)
    assert residual.applyfunc(s.cancel) == s.zeros(4)
