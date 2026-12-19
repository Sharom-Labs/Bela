"""BSGS utilities (base ordering, generator distribution) against SymPy."""

from sympy.combinatorics import Permutation as SourcePermutation
from sympy.combinatorics.util import _base_ordering as source_ordering
from sympy.combinatorics.util import _distribute_gens_by_base as source_distribute
from sympy.combinatorics.util import _strong_gens_from_distr as source_strong
from sympy_bela.sympy.combinatorics import Permutation
from sympy_bela.sympy.combinatorics.util import (
    _base_ordering,
    _distribute_gens_by_base,
    _strong_gens_from_distr,
)


def arrays(values):
    return [v.array_form for v in values]


def test_ordering_and_distribution():
    base = [1, 0]
    assert _base_ordering(base, 3) == source_ordering(base, 3)
    actual = [Permutation(0, 1, 2), Permutation(0, 1, size=3)]
    expected = [SourcePermutation(0, 1, 2), SourcePermutation(0, 1, size=3)]
    distr = _distribute_gens_by_base(base, actual)
    source = source_distribute(base, expected)
    assert [arrays(row) for row in distr] == [arrays(row) for row in source]
    assert arrays(_strong_gens_from_distr(distr)) == arrays(source_strong(source))
