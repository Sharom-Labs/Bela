"""An exponent that evaluates to NaN or infinity is no integer multiple."""

import sympy_bela.sympy as sp


def test_operations():
    e = sp.exp(sp.besselj(0, sp.nan))
    assert sp.simplify(e - 1) == e - 1
    assert sp.arg(e) == sp.Mod(sp.im(sp.besselj(0, sp.nan)), 2 * sp.pi)
    assert e.equals(1) is None
