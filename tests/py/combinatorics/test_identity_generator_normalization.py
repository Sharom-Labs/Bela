"""Identity-only normalization must retain the group's action degree."""

import pytest
from sympy_bela.sympy.combinatorics.perm_groups import PermutationGroup
from sympy_bela.sympy.combinatorics.permutations import Permutation


@pytest.mark.parametrize("degree", [0, 1, 2, 4, 7])
@pytest.mark.parametrize("copies", [2, 3])
@pytest.mark.parametrize("dups", [False, True])
@pytest.mark.parametrize("style", ["positional", "list"])
def test_duplicate_identities_keep_one_generator_and_the_complete_action(
    degree, copies, dups, style
):
    identity = Permutation(list(range(degree)))
    arguments = [identity] * copies
    group = PermutationGroup(
        *(arguments if style == "positional" else [arguments]), dups=dups
    )
    assert group.degree == degree
    assert len(group.generators) == 1
    assert group.generators[0] == identity
    assert group.is_trivial
    assert group.order() == 1
    assert group.orbits() == [{i} for i in range(degree)]
    assert list(group.generate_schreier_sims(af=True)) == [list(range(degree))]


@pytest.mark.parametrize("dups", [False, True])
def test_different_identity_sizes_retain_the_normalized_degree(dups):
    group = PermutationGroup(Permutation(2), Permutation(5), dups=dups)
    assert group.degree == 6
    assert len(group.generators) == 1
    assert group.generators[0].array_form == list(range(6))
    assert group.is_trivial


@pytest.mark.parametrize("dups", [False, True])
def test_nonidentity_duplicate_policy_is_unchanged(dups):
    identity = Permutation(3)
    swap = Permutation([1, 0, 2, 3])
    group = PermutationGroup(identity, swap, swap, identity, dups=dups)
    assert len(group.generators) == (1 if dups else 2)
    assert all(g == swap for g in group.generators)
    assert group.degree == 4
    assert group.order() == 2


@pytest.mark.parametrize("dups", [False, True])
def test_empty_constructor_keeps_the_empty_identity(dups):
    group = PermutationGroup(dups=dups)
    assert group.degree == 0
    assert len(group.generators) == 1
    assert group.is_trivial
