"""LLL's exact QQ updates must retain the basis and unimodular transform."""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("seed", range(12))
@pytest.mark.parametrize("delta", [(3, 4), (5, 6)])
def test_lll_seeded_exact_basis_and_transform(seed, delta):
    rng = random.Random(seed)
    # An identity minor guarantees independent rows; the remaining entries
    # exercise Gram-Schmidt fractions, size reduction, and Lovasz swaps.
    rows = [
        [int(i == j) for j in range(4)]
        + [rng.randrange(-(2**32), 2**32) for _ in range(2)]
        for i in range(4)
    ]
    source = sympy_bela.Matrix(rows)
    expected, expected_t = sympy.Matrix(rows).lll_transform(sympy.Rational(*delta))
    reduced, transform = source.lll_transform(sympy_bela.Rational(*delta))
    assert reduced.tolist() == expected.tolist()
    assert transform.tolist() == expected_t.tolist()
    assert transform * source == reduced
    assert abs(transform.det()) == 1
    assert source.tolist() == rows
    assert source.lll(sympy_bela.Rational(*delta)) == reduced


@pytest.mark.parametrize("matrix_class", [sympy_bela.Matrix, sympy_bela.SparseMatrix])
def test_lll_near_orthogonal_basis_returns_independent_results(matrix_class):
    rows = [
        [3000 + i if i == j else (i * 31 + j * 17) % 101 - 50 for j in range(24)]
        for i in range(24)
    ]
    source = matrix_class(rows)
    reduced, transform = source.lll_transform()
    assert type(reduced) is type(transform) is type(source)
    assert transform == sympy_bela.eye(24)
    assert reduced == source.lll() == source
    reduced[0, 0] = 0
    assert source[0, 0] == 3000


@pytest.mark.parametrize("mu", [4, 5, 6])
def test_lll_size_reduction_near_half(mu):
    # The first two rows have projection coefficient mu/10; the tail
    # is orthogonal, so only the first row can reduce the second.
    source = 10 * sympy_bela.eye(8)
    source[1, 0] = mu
    reduced, transform = source.lll_transform()
    expected = sympy_bela.eye(8)
    expected[1, 0] = 0 if mu <= 5 else -1
    assert transform == expected
    assert reduced == expected * source


def test_lll_integral_float_entries_convert_to_zz():
    rows = [[1.0, 0.0, 0.0, 4.0], [0.0, 1.0, 0.0, 3.0], [0.0, 0.0, 1.0, 2.0]]
    expected, expected_t = sympy.Matrix(rows).lll_transform()
    reduced, transform = sympy_bela.Matrix(rows).lll_transform()
    assert reduced.tolist() == expected.tolist()
    assert transform.tolist() == expected_t.tolist()
    assert sympy_bela.Matrix(rows).lll() == reduced
