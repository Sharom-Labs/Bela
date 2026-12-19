"""Multiset partition counts (nT) versus independent enumeration, including terminal bounds."""

import pytest
from sympy.utilities.iterables import multiset_partitions
from sympy_bela.sympy.functions.combinatorial.numbers import nT


@pytest.mark.parametrize(
    "counts",
    [
        [],
        [0],
        [1],
        [2],
        [2, 1],
        [2, 2],
        [3, 2, 1],
        [1, 1, 1, 1, 1, 1],
        [0, 2, 0, 1],
        [2, 1, 1, 1],
        [1, 3, 2],
        [2, 0, 2],
    ],
)
def test_counts_match_enumeration_for_every_block_count(counts):
    items = [label for label, count in enumerate(counts) for _ in range(count)]
    partitions = list(multiset_partitions(items))
    assert nT(items) == len(partitions)
    for k in range(len(items) + 3):
        expected = sum(len(partition) == k for partition in partitions)
        assert nT(items, k) == expected
