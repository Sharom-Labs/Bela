"""The combinatorial generators of ``sympy_bela.utilities.iterables`` against
SymPy's: the same items in the same order, the same types and the same
reuse of mutable lists."""

import pytest
from utilities_compare import check

CASES = [
    ("partitions", (6,), {}),
    ("partitions", (6,), {"k": 2}),
    ("partitions", (6,), {"m": 2}),
    ("partitions", (7,), {"m": 3, "k": 3, "size": True}),
    ("partitions", (0,), {}),
    ("partitions", (-1.5,), {}),
    ("partitions", (5.0,), {}),
    ("partitions", (8,), {"m": 2, "k": 2}),
    ("ordered_partitions", (6,), {}),
    ("ordered_partitions", (6, 3), {}),
    ("ordered_partitions", (6, 3, False), {}),
    ("ordered_partitions", (7, 2), {}),
    ("ordered_partitions", (0,), {}),
    ("ordered_partitions", (4, 4), {}),
    ("ordered_partitions", (5, 1), {}),
    ("binary_partitions", (10,), {}),
    ("binary_partitions", (1,), {}),
    ("binary_partitions", (7,), {}),
    ("binary_partitions", (0,), {}),
    ("_set_partitions", (4,), {}),
    ("_partition", ("abc", [0, -1, 0], 2), {}),
    ("_partition", ("abc", 2, [0, 1, 0]), {}),
    ("multiset_partitions", ([1, 2, 3, 4],), {}),
    ("multiset_partitions", ([1, 2, 3, 4], 2), {}),
    ("multiset_partitions", ("aabbc",), {}),
    ("multiset_partitions", ("aabbc", 3), {}),
    ("multiset_partitions", ([3, 1, 1, 2, 3],), {}),
    ("multiset_partitions", ("aaaa",), {}),
    ("multiset_partitions", ("aaaa", 2), {}),
    ("multiset_partitions", ([1, 1, 1],), {"m": 1}),
    ("multiset_partitions", (4,), {}),
    ("multiset_partitions", (4, 2), {}),
    ("multiset_partitions", (3, 5), {}),
    ("multiset_partitions", ("a",), {}),
    ("multiset_partitions", ([],), {}),
    ("multiset_partitions", ([0, 0, 1, 1, 2], 0), {}),
    ("sequence_partitions", ([1, 2, 3, 4], 2), {}),
    ("sequence_partitions", ("abcd", 3), {}),
    ("sequence_partitions", ([1, 2], 1), {}),
    ("sequence_partitions", ([], 1), {}),
    ("sequence_partitions", ([1, 2], 0), {}),
    ("sequence_partitions_empty", ([1, 2, 3], 2), {}),
    ("sequence_partitions_empty", ([], 2), {}),
    ("sequence_partitions_empty", ([1], 0), {}),
    ("kbins", (list(range(4)), 2), {}),
    ("kbins", ([1, 1, 2], 2), {"ordered": None}),
    ("kbins", ([1, 1, 2], 2), {"ordered": 0}),
    ("kbins", ([1, 1, 2], 2), {"ordered": 1}),
    ("kbins", ([1, 1, 2], 2), {"ordered": 10}),
    ("kbins", ([1, 1, 2], 2), {"ordered": 11}),
    ("kbins", ([1, 2, 3], 2), {"ordered": 0}),
    ("kbins", ([1, 2, 3], 2), {"ordered": 10}),
    ("kbins", ([1, 2, 3], 2), {"ordered": 1}),
    ("kbins", ("aab", 2), {"ordered": 1}),
    ("kbins", ([1, 2], 2), {"ordered": 5}),
    ("multiset_permutations", ("aab",), {}),
    ("multiset_permutations", ("banana",), {}),
    ("multiset_permutations", ("banana", 2), {}),
    ("multiset_permutations", ({"a": 2, "b": 1},), {}),
    ("multiset_permutations", ({"a": -1},), {}),
    ("multiset_permutations", ([],), {}),
    ("multiset_permutations", ([], 0), {}),
    ("multiset_permutations", ("ab", 3), {}),
    ("multiset_permutations", ([3, 1, 2],), {}),
    ("multiset_permutations", ([[1], [0], [1]],), {}),
    ("multiset_combinations", ("baby", 3), {}),
    ("multiset_combinations", ("aabbbc", 3), {}),
    ("multiset_combinations", ({"a": 2, "b": 0, "c": 3}, 2), {}),
    ("multiset_combinations", ("ab", 0), {}),
    ("multiset_combinations", ("ab", 3), {}),
    ("multiset_combinations", ([[1], [1], [2]], 2), {}),
    ("permute_signs", ((0, 1, 2),), {}),
    ("permute_signs", ([1, -2, 0, 3],), {}),
    ("signed_permutations", ((0, 1, 2),), {}),
    ("generate_bell", (4,), {}),
    ("generate_bell", (1,), {}),
    ("generate_bell", (0,), {}),
    ("generate_involutions", (4,), {}),
    ("generate_derangements", ([0, 1, 2, 3],), {}),
    ("generate_derangements", ("aabb",), {}),
    ("generate_derangements", ([0, 1, 1],), {}),
    ("multiset_derangements", ("abbc",), {}),
    ("multiset_derangements", ("aabb",), {}),
    ("multiset_derangements", ("aabcd",), {}),
    ("multiset_derangements", ("aaabbbcc",), {}),
    ("multiset_derangements", ("abc",), {}),
    ("multiset_derangements", ("aaab",), {}),
    ("multiset_derangements", ([[0], [0], [1], [1]],), {}),
    ("multiset_derangements", ([1, 2, 2, 3, 3, 3, 4],), {}),
    ("necklaces", (4, 2), {}),
    ("necklaces", (0, 2), {}),
    ("necklaces", (3, 0), {}),
    ("necklaces", (6, 3), {"free": True}),
    ("bracelets", (5, 2), {}),
    ("generate_oriented_forest", (4,), {}),
    ("generate_oriented_forest", (1,), {}),
    ("rotations", ([1, 2, 3],), {}),
    ("rotations", ("abc", -1), {}),
    ("variations", ([1, 2, 3], 2), {}),
    ("variations", ([1, 2, 3], 2), {"repetition": True}),
    ("variations", ([1, 2], 3), {}),
    ("variations", ([1, 2], 0), {"repetition": True}),
    ("subsets", ([1, 2, 3],), {}),
    ("subsets", ([1, 2, 3], 2), {}),
    ("subsets", ([1, 2], None, True), {}),
    ("subsets", ([1, 2, 3], 2, True), {}),
    ("ibin", (5,), {}),
    ("ibin", (5, 6), {}),
    ("ibin", (5, 6), {"str": True}),
    ("ibin", (3, "all"), {}),
    ("ibin", (3, "all"), {"str": True}),
    ("ibin", (-1,), {}),
    ("ibin", (5, 2), {}),
    ("iproduct", ([1, 2], [3, 4, 5]), {}),
    ("iproduct", ([1, 2], [3], [4, 5]), {}),
    ("iproduct", ([1, 2, 3],), {}),
    ("iproduct", (), {}),
    ("iproduct", ([], [1]), {}),
    ("prefixes", ([1, 2, 3],), {}),
    ("postfixes", ("abc",), {}),
    ("uniq", ([4, 1, 1, 4, 2],), {}),
    ("uniq", ([[1], [2], [1]],), {}),
    ("uniq", ([1, [2], 1, [2], 3],), {}),
    ("uniq", ([1, 2, 1, 3],), {}),
    ("uniq", ([1, [1], 1, [1]],), {}),
    ("roundrobin", ("ABC", "D", "EF"), {}),
    ("numbered_symbols", (), {}),
    ("numbered_symbols", ("y",), {"start": 3}),
    ("random_derangement", ("aaab",), {"choice": lambda s: s[0]}),
]


@pytest.mark.parametrize(
    ("name", "args", "kwargs"), CASES, ids=[f"{c[0]}-{i}" for i, c in enumerate(CASES)]
)
def test_same_items_as_sympy(name, args, kwargs):
    check("iterables", name, *args, **kwargs)


def test_large_counts_agree():
    from sympy.utilities import iterables as sp
    from sympy_bela.sympy.utilities import iterables as rs

    assert sum(1 for _ in rs.partitions(30)) == sum(1 for _ in sp.partitions(30))
    a = [p for p in rs.multiset_partitions([0, 0, 1, 1, 2, 2, 3], 3)]
    b = [p for p in sp.multiset_partitions([0, 0, 1, 1, 2, 2, 3], 3)]
    assert a == b
    assert list(rs.multiset_permutations("aabbcd", 4)) == list(
        sp.multiset_permutations("aabbcd", 4)
    )


def test_generators_check_arguments_when_run():
    from sympy_bela.sympy.utilities import iterables as rs

    g = rs.generate_bell(0)
    with pytest.raises(ValueError):
        next(g)
    g = rs.partitions(2.5)
    with pytest.raises(ValueError):
        next(g)


@pytest.mark.parametrize("t", ["aabbc", "abcd", "aaabbc", "aabb", "aaab"])
@pytest.mark.parametrize("strict", [True, False])
def test_random_derangement_takes_sympys_draws(t, strict):
    import random

    from sympy.utilities import iterables as sp
    from sympy_bela.sympy.utilities import iterables as rs

    for seed in range(5):
        try:
            b = sp.random_derangement(t, random.Random(seed).choice, strict)
        except ValueError:
            with pytest.raises(ValueError):
                rs.random_derangement(t, random.Random(seed).choice, strict)
            continue
        assert rs.random_derangement(t, random.Random(seed).choice, strict) == b


def test_random_derangement_preserves_choice_trace():
    import sympy.utilities.iterables as sp
    import sympy_bela.sympy.utilities.iterables as rs

    results = []
    for lib in (sp, rs):
        trace = []

        def choice(options, trace=trace):
            trace.append(list(options))
            return options[0]

        results.append((lib.random_derangement([1, 2, 3], choice=choice), trace))
    assert results[0] == results[1]
    assert results[0][0] == [2, 3, 1]


def history(generator, vectors=False):
    """Each yielded item, which earlier item object it is (SymPy reuses
    lists), and the final contents of every yielded object."""
    yielded, snapshots, aliases = [], [], []
    for value in generator:
        current = value[1] if vectors else value
        aliases.append(
            next((i for i, old in enumerate(yielded) if old is current), len(yielded))
        )
        yielded.append(current)
        snapshots.append((value[0], list(current)) if vectors else list(current))
    return snapshots, aliases, [list(value) for value in yielded]


@pytest.mark.parametrize(
    ("name", "args", "kwargs", "vectors"),
    [
        ("ordered_partitions", (8,), {"m": 3, "sort": False}, False),
        ("ordered_partitions", (7,), {}, False),
        ("binary_partitions", (6,), {}, False),
        ("_set_partitions", (4,), {}, True),
        ("multiset_derangements", ([1, 1, 2, 2],), {}, False),
        ("multiset_derangements", ([1, 2, 3],), {}, False),
    ],
)
def test_generator_snapshots_and_aliases(name, args, kwargs, vectors):
    import sympy.utilities.iterables as sp
    import sympy_bela.sympy.utilities.iterables as rs

    source, native = (
        history(getattr(lib, name)(*args, **kwargs), vectors) for lib in (sp, rs)
    )
    assert native == source


def test_multiset_derangement_yielded_list_mutations():
    import sympy.utilities.iterables as sp
    import sympy_bela.sympy.utilities.iterables as rs

    observations = []
    for lib in (sp, rs):
        generator = lib.multiset_derangements([1, 1, 2, 2, 3, 3])
        first = next(generator)
        first.append("tail")
        second = next(generator)
        observations.append((second is first, list(second)))
    assert observations[0] == observations[1]


@pytest.mark.parametrize("name", ["_set_partitions", "_partition"])
def test_private_helper_signatures(name):
    import inspect

    import sympy.utilities.iterables as sp
    import sympy_bela.sympy.utilities.iterables as rs

    assert inspect.signature(getattr(rs, name)) == inspect.signature(getattr(sp, name))
