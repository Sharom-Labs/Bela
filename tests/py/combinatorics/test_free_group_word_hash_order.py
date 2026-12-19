"""Free-group word hashing must not discard noncommutative order or repeats."""

from itertools import permutations

from sympy_bela.sympy.combinatorics.free_groups import free_group


def test_word_permutations_do_not_share_one_hash_bucket():
    _, x, y, z, w = free_group("x y z w")
    words = [a * b * c * d for a, b, c, d in permutations([x, y, z, w])]
    assert len(set(words)) == 24
    assert len({hash(word) for word in words}) == 24
    lookup = dict(zip(words, range(24), strict=True))
    assert [lookup[word] for word in words] == list(range(24))


def test_hash_retains_multiplicity_and_canonical_equality():
    _, x, y = free_group("x y")
    assert hash(x * y * x) != hash(x * y)
    assert x * x * y == x**2 * y
    assert hash(x * x * y) == hash(x**2 * y)
    assert hash(x * y) == hash(x * y)
