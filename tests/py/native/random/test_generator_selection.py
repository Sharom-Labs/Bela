"""Generator selection uses SymPy's private exact stream, not stdlib state."""

import pytest
import sympy.core.random as reference_random
import sympy_bela._random as our_random
from sympy.combinatorics import SymmetricGroup as ReferenceGroup
from sympy_bela.sympy.combinatorics import SymmetricGroup


@pytest.fixture(autouse=True)
def restore_streams():
    ours, expected = our_random.rng.getstate(), reference_random.rng.getstate()
    yield
    our_random.rng.setstate(ours)
    reference_random.rng.setstate(expected)


@pytest.mark.parametrize("seed", [17, -(2**100), True, [9, -1, 0, 1, 0]])
def test_seeded_products_and_private_stream_continuation(seed):
    group, expected = SymmetricGroup(3), ReferenceGroup(3)
    our_random.seed(123)
    reference_random.seed(123)
    before = seed.copy() if isinstance(seed, list) else seed
    actual = group.make_perm(3, seed)
    assert str(actual) == str(expected.make_perm(3, seed))
    assert our_random.rng.getstate() == reference_random.rng.getstate()
    assert seed == before


def test_unseeded_products_advance_the_real_private_generator():
    our_random.seed(123)
    reference_random.seed(123)
    assert str(SymmetricGroup(4).make_perm(20)) == str(ReferenceGroup(4).make_perm(20))
    assert our_random.rng.getstate() == reference_random.rng.getstate()


def test_draw_callback_can_reenter_the_same_group_and_preserves_errors(monkeypatch):
    group = SymmetricGroup(3)

    def draw(n):
        assert group.order() == 6
        return 0

    monkeypatch.setattr(our_random, "randrange", draw)
    group.make_perm(3)
    error = RuntimeError("user draw")

    def fail(n):
        raise error

    monkeypatch.setattr(our_random, "randrange", fail)
    with pytest.raises(RuntimeError) as caught:
        group.make_perm(1)
    assert caught.value is error


def test_failed_int_coercion_does_not_leave_a_pending_runtime_exception():
    class Count:
        def __int__(self):
            raise TypeError("coercion error")

    with pytest.raises(ValueError, match="n must be an integer or a sequence"):
        SymmetricGroup(3).make_perm(Count())
