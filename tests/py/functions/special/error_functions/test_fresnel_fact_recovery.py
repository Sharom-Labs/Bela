"""A value without a number leaves facts undecided, each time they are asked."""

import pytest
import sympy_bela.sympy as sp


@pytest.mark.parametrize("function", [sp.fresnels, sp.fresnelc])
def test_facts_stay_undecided(function):
    value = function(sp.nan)
    for _ in range(2):
        assert value.is_extended_real is None
        assert sp.cos(value).args == (value,)
        assert value.evalf() is sp.nan
    assert sp.sin(sp.pi) == 0
    assert sp.cos(sp.pi) == -1
