"""The robust integer protocol preserves held non-real operations."""

import sympy_bela.sympy as sympy_bela


def test_nonreal_quotient_cannot_invent_a_numeric_mod_remainder():
    value = sympy_bela.Mod(sympy_bela.I, -432)
    assert value.func is sympy_bela.Mod
    assert value.args == (sympy_bela.I, sympy_bela.Integer(-432))
    # Unknown gamma realness must not collapse an undefined zero power.
    argument = sympy_bela.gamma(sympy_bela.LambertW(sympy_bela.nan))
    assert argument.is_real is None
    assert (0**argument).func is sympy_bela.Pow
