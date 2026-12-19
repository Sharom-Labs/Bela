"""Shared random mathematics against CPython, including exact draw boundaries."""

import random
import struct
import sys

import pytest
from sympy_bela import _sympy_bela

NAMES = [
    "new",
    "draw",
    "bits",
    "range",
    "choice",
    "sample",
    "shuffled",
    "uniform",
    "gauss",
    "normalvariate",
]
OPS = {
    name: _sympy_bela._native_function("_random_" + name, sys.modules[__name__])
    for name in NAMES
}


def same_float(actual, expected):
    assert isinstance(actual, float)
    assert struct.pack("d", actual) == struct.pack("d", expected)


def check_mixed(native, reference):
    for k in (0, 1, 31, 32, 33, 64, 127, 1024, 19937):
        assert OPS["bits"](native, k) == reference.getrandbits(k)
    for _ in range(5):
        same_float(OPS["draw"](native), reference.random())
    for bounds in ((10,), (-10, 8), (19, -200, -7), (-(2**100), 2**128, 37)):
        assert OPS["range"](native, *bounds) == reference.randrange(*bounds)
    for name, bounds in (
        ("uniform", (-3.5, 27.5)),
        ("gauss", (2.25, -3.5)),
        ("uniform", (0, 1)),
        ("normalvariate", (1.0, 2.25)),
        ("gauss", (-1.0, 0.5)),
    ):
        same_float(OPS[name](native, *bounds), getattr(reference, name)(*bounds))
    for n, k in (
        (0, 0),
        (1, 1),
        (20, 3),
        (21, 7),
        (85, 6),
        (86, 6),
        (100, 50),
        (10000, 4),
    ):
        population = list(range(n))
        assert OPS["sample"](native, population, k) == reference.sample(population, k)
        expected = population.copy()
        reference.shuffle(expected)
        assert OPS["shuffled"](native, population) == expected
        if population:
            assert OPS["choice"](native, population) == reference.choice(population)
    for counts, k in (([4, 2], 5), ([0, 3], 3), ([0, 0], 0), ([4, -1], 2)):
        try:
            expected = reference.sample(["a", "b"], k, counts=counts)
        except ValueError as exc:
            with pytest.raises(type(exc)) as actual:
                OPS["sample"](native, ["a", "b"], k, counts=counts)
            assert str(actual.value) == str(exc)
        else:
            assert OPS["sample"](native, ["a", "b"], k, counts=counts) == expected
    for population in ("a☃z", b"a\x00\xff"):
        assert OPS["sample"](native, population, 2) == reference.sample(population, 2)
        assert OPS["choice"](native, population) == reference.choice(population)
    same_float(OPS["draw"](native), reference.random())


@pytest.mark.parametrize(
    "seed",
    [
        0,
        1,
        -1234,
        2**129 + 995,
        "",
        "simmers ☃",
        b"\0a\xff",
        bytes(range(256)),
        bytearray(b"seed"),
        1.25,
        -2.5,
        float("inf"),
        float("-inf"),
        float("nan"),
    ],
)
def test_native_seeded_stream(seed):
    check_mixed(OPS["new"](seed), random.Random(seed))


@pytest.mark.parametrize("seed", [0, 1729, 2**129 + 995])
def test_existing_host_random_uses_the_same_math_and_state(seed):
    actual, expected = random.Random(seed), random.Random(seed)
    check_mixed(actual, expected)
    assert actual.getstate() == expected.getstate()


def test_global_stream_is_the_real_stdlib_singleton():
    state = random.getstate()
    try:
        random.seed(1927)
        expected = random.Random(1927)
        check_mixed(None, expected)
        assert random.getstate() == expected.getstate()
    finally:
        random.setstate(state)


def test_gaussian_cache_interoperates_in_both_directions():
    actual, expected = random.Random(14), random.Random(14)
    same_float(actual.gauss(), expected.gauss())
    same_float(OPS["gauss"](actual), expected.gauss())
    same_float(OPS["gauss"](actual), expected.gauss())
    same_float(actual.gauss(), expected.gauss())
    assert actual.getstate() == expected.getstate()


def test_user_random_override_remains_a_runtime_service():
    class Controlled(random.Random):
        def random(self):
            return super().random() / 2.0

    actual, expected = Controlled(12), Controlled(12)
    assert OPS["range"](actual, 99) == expected.randrange(99)
    assert OPS["sample"](actual, list(range(100)), 4) == expected.sample(
        list(range(100)), 4
    )
    same_float(OPS["normalvariate"](actual), expected.normalvariate())


@pytest.mark.parametrize(
    "name,args",
    [
        ("bits", (-1,)),
        ("range", (0,)),
        ("range", (3, 3)),
        ("range", (1, 4, 0)),
        ("range", (10, None, 1.0)),
        ("choice", ([],)),
        ("sample", ([1, 2], 3)),
        ("sample", ({1, 2}, 1)),
    ],
)
def test_invalid_draw_does_not_advance_the_stream(name, args):
    native, expected = OPS["new"](0), random.Random(0)
    reference_name = {"bits": "getrandbits", "range": "randrange"}.get(name, name)
    with pytest.raises(Exception) as reference:
        getattr(expected, reference_name)(*args)
    with pytest.raises(type(reference.value)) as actual:
        OPS[name](native, *args)
    assert str(actual.value) == str(reference.value)
    same_float(OPS["draw"](native), expected.random())
