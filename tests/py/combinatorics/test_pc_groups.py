"""Polycyclic groups: collectors, words, membership and the PermutationGroup factory."""

import importlib

import pytest
import sympy  # noqa: F401


def cyclic_owner(lib, order=3, symbols=None):
    permutations = importlib.import_module(f"{lib}.combinatorics.permutations")
    groups = importlib.import_module(f"{lib}.combinatorics.perm_groups")
    pc = importlib.import_module(f"{lib}.combinatorics.pc_groups")
    generator = permutations.Permutation(list(range(1, order)) + [0])
    sequence = [generator]
    series = [
        groups.PermutationGroup(generator),
        groups.PermutationGroup(permutations.Permutation(order - 1)),
    ]
    orders = [order]
    if symbols is None:
        owner = pc.PolycyclicGroup(sequence, series, orders)
    else:
        free = importlib.import_module(f"{lib}.combinatorics.free_groups").free_group(
            symbols
        )[0]
        collector = pc.Collector(sequence, series, orders, free)
        owner = pc.PolycyclicGroup(sequence, series, orders, collector)
    return owner, generator, sequence, series, orders


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("symbols", [None, "z"])
def test_canonical_constructor_word_parent_and_live_aliases(lib, symbols):
    owner, generator, sequence, series, orders = cyclic_owner(lib, symbols=symbols)
    collector = owner.collector
    assert owner.pcgs is collector.pcgs is sequence
    assert owner.pc_series is collector.pc_series is series
    assert owner.relative_order is collector.relative_order is orders
    assert owner.length() == 1
    assert owner.is_prime_order() is True
    assert collector.exponent_vector(generator) == [1]
    assert collector.depth(generator) == 1
    assert collector.leading_exponent(generator) == 1
    assert collector.leading_exponent(generator**3) is None
    group = collector.free_group
    x = group.generators[0]
    assert collector.collected_word(x) is x
    assert collector.collected_word(x**4) == x
    assert collector.collected_word(x**-1) == x**2
    assert collector.collected_word(x**4).group is group
    assert collector.subword_index(x**4, x**2) == (0, 2)
    assert collector.subword_index(x, x**2) == (-1, -1)
    assert collector.relations() == ({x**3: ()}, {})
    assert collector.pc_presentation is not collector.relations()[0]
    assert collector.minimal_uncollected_subword(x**4) == ((group.symbols[0], 4),)
    orders[0] = 5
    assert collector.minimal_uncollected_subword(x**4) is None
    orders[0] = 4
    assert owner.is_prime_order() is False
    sequence.append(generator**2)
    assert owner.length() == 2


def test_adopted_final_depth_and_identity_membership_corrections():
    # Existing adoption #28651: retain the final nonidentity depth and compare
    # against an identity permutation, rather than the Python integer 1.
    owner, generator, _, _, _ = cyclic_owner("sympy_bela")
    collector = owner.collector
    queue = [generator]
    induced = collector.induced_pcgs(queue)
    assert len(induced) == 1
    assert induced[0] == generator
    assert collector.constructive_membership_test(induced, generator) == [1]
    assert collector.constructive_membership_test(induced, generator**3) == [0]


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_word_new_is_raw_allocation_with_retained_parent(lib):
    module = importlib.import_module(f"{lib}.combinatorics.free_groups")
    group, x = module.free_group("x")
    symbol = group.symbols[0]
    raw = ((symbol, 0), (symbol, 2))
    word = x.new(iter(raw))
    assert word.array_form == raw
    assert word.group is group
    assert x.new(()).group is group


@pytest.mark.parametrize(
    ("order", "power", "target", "expected"),
    [(5, 2, 1, [3]), (6, 2, 4, [2]), (6, 2, 3, False)],
)
def test_membership_solves_the_leading_congruence(order, power, target, expected):
    owner, generator, _, _, _ = cyclic_owner("sympy_bela", order=order)
    collector = owner.collector
    depth = collector.depth
    calls = 0

    def bounded(element):
        nonlocal calls
        calls += 1
        if calls > 128:
            pytest.fail("native membership did not make progress")
        return depth(element)

    collector.depth = bounded
    result = collector.constructive_membership_test(
        [generator**power], generator**target
    )
    assert result == expected
    if expected is not False:
        assert (generator**power) ** result[0] == generator**target


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_subword_comparison_retains_the_word_parent(lib):
    owner, _, _, _, _ = cyclic_owner(lib)
    free_group = importlib.import_module(f"{lib}.combinatorics.free_groups").free_group
    _, x, y = free_group("x, y")
    _, other_x, _ = free_group("x, z")
    assert owner.collector.subword_index(x * y, other_x) == (-1, -1)
    assert owner.collector.subword_index(x * y, x) == (0, 1)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_permutation_group_factory_returns_canonical_live_owners(lib):
    named = importlib.import_module(f"{lib}.combinatorics.named_groups")
    owner = named.SymmetricGroup(3).polycyclic_group()
    assert owner.length() == 2
    assert owner.is_prime_order() is True
    assert owner.collector.pcgs is owner.pcgs
    assert owner.collector.relative_order is owner.relative_order
    assert owner.collector.pc_series is owner.pc_series
    for i, generator in enumerate(owner.pcgs):
        assert owner.collector.exponent_vector(generator) == [
            int(j == i) for j in range(2)
        ]
    with pytest.raises(ValueError, match="solvable"):
        named.AlternatingGroup(5).polycyclic_group()
