"""The shared table retains permutation values and generator ordering."""

import pytest
from sympy_bela.sympy import PermutationMatrix
from sympy_bela.sympy.combinatorics import Permutation, PermutationGroup


def test_permutation_unrank_lex_round_trip():
    p = Permutation.unrank_lex(4, 5)
    assert p.array_form == [0, 3, 2, 1]
    assert p.copy().rank() == 5


def test_group_receiver_is_not_any_opaque_over_permutations():
    matrix = PermutationMatrix(Permutation(0, 1))
    with pytest.raises(TypeError, match="expected a PermutationGroup"):
        PermutationGroup.order(matrix)
