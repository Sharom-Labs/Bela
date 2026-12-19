"""Primitive-root generators retain order and stream large residue spaces."""

from itertools import islice
from types import GeneratorType

import pytest
import sympy.ntheory.residue_ntheory as reference
import sympy_bela.sympy.ntheory.residue_ntheory as implementation


@pytest.mark.parametrize("p", [3, 5, 7, 11, 13, 17])
@pytest.mark.parametrize("e", [1, 2, 3])
@pytest.mark.parametrize("doubled", [False, True])
def test_complete_enumeration_matches_sympy(p, e, doubled):
    name = f"_primitive_root_prime_power{'2' if doubled else ''}_iter"
    roots = getattr(implementation, name)(p, e)
    assert isinstance(roots, GeneratorType)
    assert iter(roots) is roots
    actual = list(roots)
    assert all(type(n) is int for n in actual)
    assert actual == list(getattr(reference, name)(p, e))
    with pytest.raises(StopIteration):
        next(roots)


def test_prime_generator_remains_lazy_and_preserves_generator_protocol():
    roots = implementation._primitive_root_prime_iter(1000003)
    expected = reference._primitive_root_prime_iter(1000003)
    assert roots.send(None) == next(expected)
    assert list(islice(roots, 8)) == list(islice(expected, 8))
    roots.close()
    with pytest.raises(StopIteration):
        next(roots)


@pytest.mark.parametrize("e", [40, 41, 65])
@pytest.mark.parametrize("doubled", [False, True])
def test_finite_prefix_of_astronomical_root_space(e, doubled):
    name = f"_primitive_root_prime_power{'2' if doubled else ''}_iter"
    actual = list(islice(getattr(implementation, name)(3, e), 16))
    pe = 3**e
    expected = [2 + 9 * i for i in range(16)]
    if doubled:
        expected = [n if n % 2 else n + pe for n in expected]
    assert actual == expected
    assert all(type(n) is int for n in actual)
