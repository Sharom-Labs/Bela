"""Public nP length domain: SymPy PR #29119, not issue #29117.

Literal master outcomes, with private 1.14 kernels deliberately unchanged.
"""

import itertools
import math

import pytest
import sympy
from sympy.functions.combinatorial.numbers import nP as old_nP
from sympy_bela.sympy import Integer, Rational, Symbol, false, true
from sympy_bela.sympy.functions.combinatorial.numbers import nP


@pytest.mark.parametrize("replacement", [False, True])
@pytest.mark.parametrize("k", [-1, -7, Integer(-1), -(1 << 100), -0.5, Rational(-1, 2)])
@pytest.mark.parametrize(
    "n",
    [
        3,
        Integer(3),
        True,
        False,
        true,
        false,
        "abc",
        "aab",
        {"a": 2, "b": 1},
        [1, 2, 2],
        None,
    ],
)
def test_negative_lengths(n, k, replacement):
    with pytest.raises(ValueError, match="^k cannot be negative$"):
        nP(n, k, replacement)


@pytest.mark.parametrize("replacement", [False, True])
@pytest.mark.parametrize(
    "k", [None, 0, 1, 2, 3, 4, False, True, Integer(0), Integer(2)]
)
@pytest.mark.parametrize(
    "n", [0, 3, Integer(3), "", "abc", "aab", {"a": 2, "b": 1}, [1, 2, 2]]
)
def test_ordinary_valid_controls(n, k, replacement):
    # Transport standard/native Integers to the 1.14 reference's own type.
    ref_n = sympy.Integer(int(n)) if isinstance(n, Integer) else n
    ref_k = sympy.Integer(int(k)) if isinstance(k, Integer) else k
    expected = old_nP(ref_n, ref_k, replacement)
    actual = nP(n, k, replacement)
    assert actual == Integer(int(expected))
    assert isinstance(actual, Integer)


@pytest.mark.parametrize("replacement", [False, True])
def test_iterators_and_enumeration_identity(replacement):
    for items in ["", "abc", "aab", "aabb"]:
        for k in range(6):
            choices = (
                itertools.product(set(items), repeat=k)
                if replacement
                else itertools.permutations(items, k)
            )
            assert nP(iter(items), k, replacement) == len(set(choices))
        assert nP(iter(items), replacement=replacement) == sum(
            nP(items, k, replacement) for k in range(len(items) + 1)
        )
    for n in range(7):
        for k in range(8):
            expected = n**k if replacement else math.perm(n, k)
            assert nP(n, k, replacement) == expected


def test_negative_check_precedes_input_or_replacement_callbacks():
    events = []

    class Input:
        def __index__(self):
            events.append("input index")
            raise AssertionError("unneeded conversion")

        def __iter__(self):
            events.append("input iteration")
            raise AssertionError("unneeded enumeration")

    class Replacement:
        def __bool__(self):
            raise AssertionError("unneeded replacement conversion")

    for k in [-1, Integer(-1)]:
        with pytest.raises(ValueError, match="^k cannot be negative$"):
            nP(Input(), k, Replacement())
    assert events == []
    iterator = iter("abc")
    with pytest.raises(ValueError):
        nP(iterator, -1)
    assert list(iterator) == list("abc")


def test_index_only_length_follows_master_comparison_protocol():
    class Length:
        def __index__(self):
            raise AssertionError("comparison must fail before extraction")

    with pytest.raises(TypeError):
        nP(3, Length())


def test_comparison_truth_protocol_and_exceptions():
    error = RuntimeError("truth conversion")

    class Truth:
        def __bool__(self):
            raise error

    class Length:
        def __lt__(self, other):
            return Truth()

        def __index__(self):
            raise AssertionError("validation must not extract")

    with pytest.raises(RuntimeError) as caught:
        nP(None, Length())
    assert caught.value is error


@pytest.mark.parametrize("k", ["bad", object(), Symbol("k")])
def test_bad_comparison_before_input_enumeration(k):
    iterator = iter("abc")
    with pytest.raises(TypeError):
        nP(iterator, k)
    assert list(iterator) == list("abc")


def test_existing_noninteger_and_wide_positive_limits():
    for k in [0.5, 2.0, Rational(1, 2)]:
        with pytest.raises(TypeError):
            nP(3, k)
    large_n = 1 << 100
    assert nP(large_n, 0) == 1
    assert nP(large_n, 1) == large_n
    assert nP(large_n, 2) == large_n * (large_n - 1)
    assert nP(3, (1 << 63) - 1) == 0
    with pytest.raises(OverflowError):
        nP(3, 1 << 63)
    with pytest.raises(OverflowError):
        nP(3, 1 << 100)
    with pytest.raises(TypeError):
        nP(None, 0)
    for n in [True, False, true, false]:
        with pytest.raises(TypeError):
            nP(n, 0)
    for k in [true, false]:
        with pytest.raises(TypeError):
            nP(3, k)
