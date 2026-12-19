"""Continuous fuzz seed 99 case 18: generate_bell(10) through the C adapter.
The generator is lazy; the differential harness drained all 10! items (#112)."""


def test_generator_is_lazy():
    from sympy_bela.sympy.utilities.iterables import generate_bell

    bell = generate_bell(12)
    assert next(bell) == tuple(range(12))
    assert next(bell) == (0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 10)


def test_harness_compares_a_bounded_prefix():
    from itertools import count

    from just._capi_native_tests.rendering import GENERATOR_ITEMS, MORE_ITEMS, drain

    assert drain(iter(range(3))) == [0, 1, 2]
    exact = drain(iter(range(GENERATOR_ITEMS)))
    assert len(exact) == GENERATOR_ITEMS and exact[-1] == GENERATOR_ITEMS - 1
    endless = drain(count())
    assert len(endless) == GENERATOR_ITEMS + 1 and endless[-1] == MORE_ITEMS
