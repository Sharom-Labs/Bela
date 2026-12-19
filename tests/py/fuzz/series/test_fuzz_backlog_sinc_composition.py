"""Backlog composed-Sinc cases use the already adopted #30562 correction."""

from math import factorial

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def taylor(lib, order):
    x = lib.Symbol("x")
    # The defining entire series of sinc(z) has only even powers. Thus
    # sinc(sqrt(x)) has coefficient (-1)^k/(2k+1)! at x^k, with no branch
    # assumption on x and no use of the native result to build an oracle.
    return sum(
        lib.Rational((-1) ** k, factorial(2 * k + 1)) * x**k for k in range(order)
    ) + lib.O(x**order, x)


@pytest.mark.parametrize(("method", "order"), [("series", 6), ("nseries", 3)])
def test_ramified_sinc_composition_has_the_defining_taylor_coefficients(method, order):
    # Raw 1794690194:112 and 1794882232:139. Keep the unknown symbol and
    # original composite argument; never normalize an actual result.
    x = sympy.Symbol("x")
    old = getattr(sympy.sinc(sympy.sqrt(x)), method)(x, 0, order)
    assert old == sympy.sin(sympy.sqrt(x)) / sympy.sqrt(x)
    assert sympy.srepr(old) != sympy.srepr(taylor(sympy, order))
    # Independent live check of the defining ratio, not the broken sinc
    # method. Ordinary sin's expansion composes with sqrt correctly.
    assert (sympy.sin(sympy.sqrt(x)) / sympy.sqrt(x)).series(x, 0, order) == taylor(
        sympy, order
    )
    nx = sympy_bela.Symbol("x")
    assert nx.is_real is None
    actual = getattr(sympy_bela.sinc(sympy_bela.sqrt(nx)), method)(nx, 0, order)
    assert sympy_bela.srepr(actual) == sympy_bela.srepr(taylor(sympy_bela, order))
