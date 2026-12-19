"""Exact partition counts across scalar and mixed-multiset kernels."""

import pytest
from sympy.functions.combinatorial import numbers as oracle
from sympy_bela.sympy.functions.combinatorial import numbers as actual


def test_integer_partition_counts_match_oracle_across_both_dp_boundaries():
    for n in range(36):
        for k in range(-1, n + 3):
            result = actual._nT(n, k)
            assert type(result) is int
            assert result == oracle._nT(n, k), (n, k)
    for n, k in [(100, 98), (60, 20), (61, 20), (62, 20), (500, 250), (1000, 500)]:
        assert actual._nT(n, k) == oracle._nT(n, k)
        assert actual.nT(n, k).is_Integer
        assert int(actual.nT(n, k)) == oracle._nT(n, k)


def test_large_integer_closed_forms_and_nonexact_input_coercion():
    n = 2**200 + 29
    for k in [-1, 0, 1, 2, n - 3, n - 2, n - 1, n, n + 1]:
        assert actual._nT(n, k) == oracle._nT(n, k)
    assert actual._nT(n + 6, 3) - actual._nT(n, 3) == n + 3

    class Index:
        def __init__(self, label, value):
            self.label, self.value = label, value

        def __index__(self):
            return self.value

    assert actual._nT(Index("n", 35), Index("k", 7)) == oracle._nT(35, 7)


@pytest.mark.parametrize(
    "counts",
    [[], [0, 0], [1], [2, 2], [2, 2, 1, 1, 1], [3, 3, 3], [0, 2, 0, 3], [1] * 8],
)
def test_multiset_coefficients_through_public_histogram_interface(counts):
    multiset = dict(enumerate(counts))
    left = actual._multiset_histogram(multiset)
    right = oracle._multiset_histogram(multiset)
    for k in [None, *range(sum(counts) + 2)]:
        assert int(actual.nT(left, k)) == int(oracle.nT(right, k)), (counts, k)


def test_multiset_result_exceeds_machine_word():
    assert actual.nT([0] * 500) == 2300165032574323995027
    assert actual.nT(list(range(20))) == int(oracle.bell(20))
    assert actual.nT(actual._multiset_histogram({0: 2**64 - 1}), 1) == 1
