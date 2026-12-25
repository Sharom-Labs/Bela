"""Permutations and groups of different or no points never end in a crash."""

import pytest
from sympy_bela.sympy.combinatorics import (
    Permutation,
    PermutationGroup,
    Subset,
    SymmetricGroup,
)
from sympy_bela.sympy.combinatorics.free_groups import free_group

SMALL = Permutation([1, 0])
LARGE = Permutation([0, 1, 3, 2])


def test_products_fix_the_other_points():
    assert SMALL.mul_inv(LARGE) == LARGE.mul_inv(SMALL) == Permutation([1, 0, 3, 2])
    assert SMALL.commutes_with(LARGE) and LARGE.commutes_with(SMALL)
    assert not SMALL.commutes_with(Permutation([0, 2, 1]))
    assert Permutation([]).mul_inv(SMALL) == SMALL
    with pytest.raises(ValueError):
        SMALL.rank_nonlex(LARGE)


def test_centralizers_by_brute_force():
    big = SymmetricGroup(4)
    for g in (SMALL, Permutation([1, 2, 0]), LARGE):
        found = set(big.centralizer(PermutationGroup(g)).elements)
        extended = Permutation(g.array_form, size=4)
        expected = {p for p in big.elements if p * extended == extended * p}
        assert found == expected
    whole = SymmetricGroup(3).centralizer(PermutationGroup(LARGE))
    assert all(p * LARGE == LARGE * p for p in whole.elements)


def test_a_group_on_no_points():
    empty = PermutationGroup(Permutation([]))
    assert empty.is_transitive() and empty.is_primitive()
    assert empty.minimal_blocks() == []
    assert empty.is_normal(PermutationGroup(Permutation([0])))
    trivial = PermutationGroup(Permutation([0, 1, 2]))
    assert trivial.schreier_sims_random()[0] == []


def test_arguments_of_group_methods():
    group = SymmetricGroup(3)
    assert group.minimal_block([]) == [0, 1, 2]
    with pytest.raises(IndexError):
        group.minimal_block([0, 7])
    with pytest.raises(IndexError):
        group.schreier_sims_random(base=[5])
    with pytest.raises(ValueError):
        group.schreier_sims_incremental(gens=[Permutation([1, 2, 3, 0])])


def test_words_and_subsets():
    _, x, y = free_group("x, y")
    assert not x.power_of(x**0) and (x**0).power_of(x)
    assert ((x * y) ** 3).power_of(x * y)
    nothing = Subset([], [])
    assert nothing.next_lexicographic().subset == []
    assert nothing.prev_lexicographic().subset == []


def test_a_group_as_its_own_argument():
    # Reading the argument asks the group that the method belongs to.
    group = SymmetricGroup(3)
    for call in (
        lambda: group.minimal_block(group),
        lambda: group.schreier_sims_random(base=group),
        lambda: group.schreier_sims_incremental(base=group),
    ):
        with pytest.raises((TypeError, ValueError)):
            call()
    assert group.schreier_sims_incremental(gens=group)[0] == [0, 1]


def test_a_vector_that_leads_nowhere():
    # In a Schreier vector the way from every point ends at -1.
    with pytest.raises(ValueError):
        SymmetricGroup(3).orbit_rep(0, 1, [0, 0, 0])


def test_generators_of_a_smaller_group():
    group = PermutationGroup(Permutation(0, 1)(2, 3)(4, 5))
    _, gens = group.schreier_sims_random(None, PermutationGroup(Permutation([0])))
    assert PermutationGroup(gens).order() == 2
    _, gens = SymmetricGroup(4).schreier_sims_random(None, [Permutation([1, 0, 2, 3])])
    assert PermutationGroup(gens).order() == 24
