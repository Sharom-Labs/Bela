"""Random-dependent public operations, with live reference and state checks."""

import random
import sys
import warnings

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy.combinatorics import Permutation as SP
from sympy.combinatorics.partitions import random_integer_partition as spp
from sympy_bela import _sympy_bela
from sympy_bela.sympy.combinatorics import Permutation as SR
from sympy_bela.sympy.combinatorics.partitions import random_integer_partition as srp

seed_stream = _sympy_bela._native_function("_random_seed", sys.modules[__name__])
draw = _sympy_bela._native_function("_random_draw", sys.modules[__name__])
new = _sympy_bela._native_function("_random_new", sys.modules[__name__])


def outcome(f, *args, **kwargs):
    try:
        value = f(*args, **kwargs)
        return ("ok", str(value))
    except Exception as e:  # noqa: BLE001 - compare reference exception type and message
        return (type(e).__name__, str(e))


class IntegralBound:
    def __int__(self):
        return 2

    def __ne__(self, other):
        return other != 2


@pytest.mark.parametrize(
    "bounds",
    [
        {"min": 2.0},
        {"min": 2.5},
        {"max": 3.5},
        {"min": IntegralBound()},
    ],
)
def test_randmatrix_legacy_range_coercion(bounds):
    def run(module):
        with warnings.catch_warnings(record=True) as seen:
            warnings.simplefilter("always")
            result = outcome(module.randMatrix, 2, 2, seed=73, **bounds)
        return result, [(warning.category, str(warning.message)) for warning in seen]

    assert run(sr) == run(sp)


@pytest.mark.parametrize("seed", [0, -2, 2**200, "abc", b"\x00\xff", 1.5, None])
def test_reseed_existing_generators(seed):
    if seed is None:
        r = random.Random(0)
        seed_stream(r, seed)
        assert r.getstate()[2] is None
        return
    r = random.Random(123)
    r.gauss(0, 1)
    seed_stream(r, seed)
    assert r.getstate() == random.Random(seed).getstate()
    native = new(123)
    seed_stream(native, seed)
    assert draw(native) == random.Random(seed).random()


@pytest.mark.parametrize("n", [0, 1, 2, 7, 100, -1, True])
def test_permutation_random_state(n):
    saved = random.getstate()
    try:
        random.seed(23)
        expected = SP.random(n)
        state = random.getstate()
        random.seed(23)
        actual = SR.random(n)
        assert actual.array_form == expected.array_form
        assert random.getstate() == state
    finally:
        random.setstate(saved)


@pytest.mark.parametrize(
    "n,seed",
    [
        (1, None),
        (10, 0),
        (30, 100),
        (10, [2, 1]),
        (6, [1] * 20),
        (7, (3, 2, 1, 1)),
        (0, 0),
        (-1, 0),
        (2, []),
        (3, [100]),
        (4, 1.5),
        (2, True),
        (True, 0),
        (3, [1.0]),
        (3, ["a"]),
        (3, [None]),
    ],
)
def test_random_partition(n, seed):
    assert outcome(srp, n, seed) == outcome(spp, n, seed)


@pytest.mark.parametrize("percent", [0, 1, 12.5, 25, 50, 70, 100, -1, 101])
@pytest.mark.parametrize("symmetric", [False, True])
def test_matrix_seeded(percent, symmetric):
    assert outcome(
        sr.randMatrix, 4, seed=123, percent=percent, symmetric=symmetric
    ) == outcome(sp.randMatrix, 4, seed=123, percent=percent, symmetric=symmetric)


@pytest.mark.parametrize(
    "r,c,options",
    [
        (0, None, {}),
        (0, 3, {}),
        (3, 0, {}),
        (-1, 2, {}),
        (-2, -2, {}),
        (-2, -2, {"symmetric": True}),
        (2, 3, {"symmetric": True}),
        (2.0, 2, {}),
        (2, 2, {"min": 2.0}),
        (2, 2, {"max": 2.0}),
        (2, 2, {"min": 2.5}),
        (2, 2, {"max": 2.5}),
        (2, 2, {"min": 10, "max": 2}),
        (2, 2, {"seed": []}),
        (True, 2, {}),
        (2, 2, {"percent": "a"}),
    ],
)
def test_matrix_validation(r, c, options):
    options = {"seed": 0, **options}
    assert outcome(sr.randMatrix, r, c, **options) == outcome(
        sp.randMatrix, r, c, **options
    )


@pytest.mark.parametrize("percent", [0, 25, 100])
def test_matrix_real_provided_stream(percent):
    a = random.Random(100)
    b = random.Random(100)
    assert outcome(sr.randMatrix, 5, prng=a, percent=percent) == outcome(
        sp.randMatrix, 5, prng=b, percent=percent
    )
    assert a.getstate() == b.getstate()


def test_matrix_overridden_callbacks_interleave():
    class Source(random.Random):
        def __init__(self):
            pass

        def sample(self, population, k):
            assert isinstance(population, range)
            return iter([0, 3])

        def randint(self, a, b):
            return 7

    assert outcome(sr.randMatrix, 2, prng=Source(), percent=50) == outcome(
        sp.randMatrix, 2, prng=Source(), percent=50
    )


def test_matrix_inherited_randint_uses_overridden_randrange():
    class Source(random.Random):
        def randrange(self, *args):
            return 7

    a = Source(0)
    b = Source(0)
    assert outcome(sr.randMatrix, 2, prng=a) == outcome(sp.randMatrix, 2, prng=b)
    assert a.getstate() == b.getstate()


@pytest.mark.parametrize("seed", [[True] * 8, [1, 1.0]])
def test_partition_preserves_seed_value_semantics(seed):
    assert outcome(srp, 3, seed) == outcome(spp, 3, seed)


def test_global_reseed_is_live_and_streams_remain_separate():
    import sympy_bela._random as private

    original = random.getstate()
    other = private.rng.getstate()
    try:
        seed_stream(None, 33)
        assert random.getstate() == random.Random(33).getstate()
        assert private.rng.getstate() == other
        seed_stream(None, 44, stream="sympy")
        assert private.rng.getstate() == random.Random(44).getstate()
        assert random.getstate() == random.Random(33).getstate()
    finally:
        random.setstate(original)
        private.rng.setstate(other)


@pytest.mark.parametrize("method", ["random", "random_pr"])
def test_existing_random_groups_use_the_live_sympy_stream(method):
    import sympy.core.random as reference
    import sympy_bela._random as private
    from sympy.combinatorics.named_groups import SymmetricGroup as SG
    from sympy_bela.sympy.combinatorics.named_groups import SymmetricGroup as RG

    original = reference.rng.getstate()
    other = private.rng.getstate()
    try:
        reference.rng.seed(18)
        private.rng.seed(18)
        expected = getattr(SG(5), method)()
        actual = getattr(RG(5), method)()
        assert actual.array_form == expected.array_form
        assert private.rng.getstate() == reference.rng.getstate()
    finally:
        reference.rng.setstate(original)
        private.rng.setstate(other)


@pytest.mark.parametrize("seed", [range(3), b"\x01\x02"])
def test_partition_other_sequences(seed):
    assert outcome(srp, 2, seed) == outcome(spp, 2, seed)


def test_partition_matrix_sequence():
    assert outcome(srp, 2, sr.Matrix([[1, 2]])) == outcome(spp, 2, sp.Matrix([[1, 2]]))


def test_invalid_partition_does_not_reseed_global():
    import sympy_bela._random as private

    state = private.rng.getstate()
    assert outcome(srp, 0, 123) == outcome(spp, 0, 123)
    assert private.rng.getstate() == state
