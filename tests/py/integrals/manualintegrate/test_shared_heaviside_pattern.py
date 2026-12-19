"""The returned Wilds must retain their exclusion metadata."""

from sympy_bela.sympy import Heaviside, symbols
from sympy_bela.sympy.integrals.manualintegrate import heaviside_pattern


def test_exclusion_and_matching():
    x = symbols("x")
    pattern, m, b, g = heaviside_pattern(x)
    assert m.exclude == (x,)
    assert b.exclude == (x,)
    assert g.exclude == ()
    match = (3 * Heaviside(2 * x + 1)).match(pattern)
    assert match == {m: 2, b: 1, g: 3}
    assert (x * x).match(m) is None
