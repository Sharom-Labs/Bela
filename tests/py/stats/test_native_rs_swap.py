"""Raw iteration, field/equality order and dictionary identity for rs_swap."""

import importlib

import pytest


def test_rs_swap_exhausts_after_first_match():
    outputs = []
    for lib in ["sympy", "sympy_bela"]:
        swap = importlib.import_module(f"{lib}.stats.rv").rs_swap

        class RV:
            symbol = "x"

        value = RV()

        def bad_tail(value=value):
            yield value
            raise ValueError("tail still consumed")

        with pytest.raises(ValueError, match="tail still consumed"):
            swap([value], bad_tail())
        outputs.append(swap([value, value], [value]))
        assert len(outputs[-1]) == 1 and outputs[-1][value] is value
