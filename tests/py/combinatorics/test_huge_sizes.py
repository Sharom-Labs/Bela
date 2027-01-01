"""Sizes that no memory holds are errors."""

import pytest
from sympy_bela.sympy.combinatorics import Permutation
from sympy_bela.sympy.functions.combinatorial.numbers import stirling


@pytest.mark.parametrize(
    "call",
    [
        lambda: Permutation(2**62),
        lambda: Permutation(2**63 - 1),
        lambda: Permutation([0], size=2**62),
        lambda: Permutation([0], size=2**40),
        lambda: Permutation(size=2**62),
        lambda: Permutation([[0, 1]], size=2**62),
        lambda: Permutation(0, 2**62),
    ],
)
def test_huge_permutation(call):
    with pytest.raises(ValueError, match="too large"):
        call()


def test_sizes_still_work():
    assert Permutation(2, size=3).array_form == [0, 1, 2]
    assert Permutation([1, 0], size=4).array_form == [1, 0, 2, 3]


def test_huge_stirling():
    with pytest.raises(MemoryError):
        stirling(2**62, 2**61)


@pytest.mark.parametrize("kind", [1, 2])
def test_stirling_by_its_recurrence(kind):
    def reference(n, k):
        if n == 0 or k == 0:
            return int(n == k)
        weight = n - 1 if kind == 1 else k
        return weight * reference(n - 1, k) + reference(n - 1, k - 1)

    for n in range(9):
        for k in range(n + 1):
            assert stirling(n, k, kind=kind) == reference(n, k)


def test_large_stirling_near_the_diagonal():
    # S(n, n - 2) = C(n, 3) + 3*C(n, 4): one block of 3, or two blocks of 2.
    n = 10**4
    c3 = n * (n - 1) * (n - 2) // 6
    assert stirling(n, n - 2) == c3 + 3 * (c3 * (n - 3) // 4)
