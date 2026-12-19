"""Permutation application has an exclusive upper domain bound."""

import pytest
from sympy_bela.sympy.combinatorics.permutations import Permutation


@pytest.mark.parametrize("degree", [0, 1, 2, 4, 9])
def test_call_rejects_degree_exactly_as_other_out_of_domain_points(degree):
    array = list(reversed(range(degree)))
    permutation = Permutation(array)
    for point in range(degree):
        assert permutation(point) == array[point]
    for point in [-1, degree, degree + 1]:
        with pytest.raises(TypeError, match="should be an integer between"):
            permutation(point)
    # Array indexing remains list-like, unlike function application.
    if degree:
        assert permutation.array_form[-1] == array[-1]
    with pytest.raises(IndexError):
        permutation.array_form[degree]
