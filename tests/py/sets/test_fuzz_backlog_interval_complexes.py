"""Minimized legacy-fuzzer witnesses; compare the live reference explicitly."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("bounds", [(0, 1), (-1, 0), (0, "oo"), ("-oo", 1), ("r", 1)])
@pytest.mark.parametrize("left_open,right_open", [(False, False), (True, True)])
def test_real_interval_is_subset_of_complexes(bounds, left_open, right_open):
    def observe(lib):
        def endpoint(x):
            if x == "oo":
                return lib.oo
            if x == "-oo":
                return -lib.oo
            if x == "r":
                return lib.Symbol("r", real=True)
            return x

        interval = lib.Interval(
            *(endpoint(x) for x in bounds),
            left_open=left_open,
            right_open=right_open,
        )
        return (
            interval.is_subset(lib.S.Complexes),
            lib.srepr(lib.Complement(interval, lib.S.Complexes)),
            lib.srepr(lib.SymmetricDifference(interval, lib.S.Complexes)),
        )

    expected = observe(sympy)
    assert expected[0] is True
    assert expected[1] == "EmptySet"
    assert observe(sympy_bela) == expected
