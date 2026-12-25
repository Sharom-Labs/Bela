"""A pivot that is zero in another form never counts as a nonzero one."""

import itertools

import pytest
from sympy_bela.sympy import Matrix, log, oo, sqrt, zeros

ZERO = log(6) - log(2) - log(3)
A = Matrix([[ZERO - 3, 2, 3], [3, ZERO + 1, -3], [-9, 6, 9]])


@pytest.mark.parametrize("order", itertools.permutations(range(3)))
def test_rank_with_logarithms(order):
    m = A[:, list(order)]
    assert m.rank() == 2
    kernel = m.nullspace()
    assert len(kernel) == 1
    assert all(abs(v.evalf(30)) < 1e-20 for v in m * kernel[0])


def test_logarithms_of_fractions():
    a, b = log(12) / 7, log(18)
    zero = (2 * a * 7 - 3 * log(4) + log(4) * 2 + log(4) - 2 * log(3) - 2 * log(4)) * b
    assert Matrix([[1, 0, 0], [0, 1, 0], [0, 0, zero]]).rank() == 2


def test_a_true_difference_stays():
    assert Matrix([[1, 0, 0], [0, 1, 0], [0, 0, ZERO + log(2) ** 40]]).rank() == 3
    z = sqrt(2) + sqrt(3) - sqrt(5 + 2 * sqrt(6))
    assert Matrix([[1, 0, 0], [0, 1, 0], [0, 0, z]]).rank() == 2


def test_small_edge_cases():
    assert Matrix([]).norm(oo) == 0
    assert Matrix([]).norm(1) == 0
    assert Matrix([[1, 2], [3, 5]]).inv_mod(1) == zeros(2)
