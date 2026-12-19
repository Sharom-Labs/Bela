"""``sympy.polys.specialpolys`` against SymPy."""

import pytest
import sympy
import sympy.polys.specialpolys as s_sp
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.polys.specialpolys as r_sp


# n = 1..3 are asserted by the guarded upstream test_swinnerton_dyer_poly.
@pytest.mark.parametrize("n", range(4, 6))
def test_swinnerton_dyer(n, stored_sympy_reference):
    sx, rx = sympy.Symbol("x"), sympy_bela.Symbol("x")
    actual = str(r_sp.swinnerton_dyer_poly(n, rx))

    def reference():
        return str(s_sp.swinnerton_dyer_poly(n, sx))

    expected = (
        stored_sympy_reference(
            "str(swinnerton_dyer_poly(n, x))", {"n": n, "x": "Symbol('x')"}, reference
        )
        if n == 5
        else reference()
    )
    assert actual == expected


@pytest.mark.parametrize("n", range(1, 4))
def test_fateman(n):
    for name in ("fateman_poly_F_1", "fateman_poly_F_2", "fateman_poly_F_3"):
        r = [str(p) for p in getattr(r_sp, name)(n)]
        assert r == [str(p) for p in getattr(s_sp, name)(n)], name


@pytest.mark.parametrize("n", range(4))
def test_interpolating_poly(n):
    sx, rx = sympy.Symbol("t"), sympy_bela.Symbol("t")
    r = sympy_bela.expand(r_sp.interpolating_poly(n, rx, X=[1, 2, 4], Y=[3, 5, 6]))
    s = sympy.expand(s_sp.interpolating_poly(n, sx, X=[1, 2, 4], Y=[3, 5, 6]))
    assert str(r) == str(s)


# n = 1..6 are asserted by the guarded upstream test_cyclotomic_poly.
@pytest.mark.parametrize("n", range(7, 13))
def test_cyclotomic_poly(n):
    x = sympy_bela.Symbol("x")
    assert sympy_bela.srepr(sympy_bela.cyclotomic_poly(n, x)) == sympy.srepr(
        sympy.cyclotomic_poly(n, sympy.Symbol("x"))
    )
