"""srepr and LaTeX of the objects of ``sympy.polys`` against SymPy's:
sparse rings and fields, their elements, the domains built on them, and
``AlgebraicNumber``."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _ring_cases(M):
    from_rings = __import__(f"{M.__name__}.polys.rings", fromlist=["ring"])
    from_fields = __import__(f"{M.__name__}.polys.fields", fromlist=["field"])
    orderings = __import__(f"{M.__name__}.polys.orderings", fromlist=["lex"])
    ring, field = from_rings.ring, from_fields.field
    lex, grlex = orderings.lex, orderings.grlex
    ZZ, QQ = M.ZZ, M.QQ
    x, y = M.symbols("x y")
    _R, a, b = ring("a,b", ZZ)
    _Rt, u, v = ring("u,v", ring("s,t", ZZ)[0])
    _F, p, q = field("p,q", ZZ)
    Fuv, fu, fv = field("u,v", ZZ)
    _G, gx, gy, gz, gt = field("x,y,z,t", Fuv)
    Rq, qx, qy = ring("x,y", QQ)
    return {
        "PolyRing": ring("x,y,z", ZZ["t"], lex)[0],
        "PolyRing-grlex": ring("x,y", QQ, grlex)[0],
        "PolyRing-QQ": Rq,
        "FracField": field("x,y", QQ, grlex)[0],
        "PolyElement": 3 * a**2 * b + 1,
        "PolyElement-neg": -(a**2) * b - 3 * a + 7,
        "PolyElement-zero": a - a,
        "PolyElement-QQ": 2 * qx**2 - qy + 1,
        "PolyElement-nested": (u**2 + 3 * u * v + 1) * u - (v + 1),
        "FracElement": (3 * p**2 * q + 1) / (p - q**2),
        "FracElement-int": p / 3,
        "FracElement-nested": ((fu + 1) * gx * gy + 1)
        / ((fv - 1) * gz - gt * fu * fv - 1),
        "FractionField": QQ.frac_field(x),
        "FractionField-grlex": QQ.frac_field(x, y, order=grlex),
        "FracField-convert": QQ.frac_field(x, y).convert(x / (x + y)),
        "PolyRing-convert": QQ[x, y].convert(x + y),
        "AlgebraicNumber": M.AlgebraicNumber(M.sqrt(2)),
        "AlgebraicNumber-reduced": M.AlgebraicNumber(M.sqrt(2), [1, 0, 0]),
        "AlgebraicNumber-coeffs": M.AlgebraicNumber(M.sqrt(2), [M.Rational(1, 2), 3]),
        "AlgebraicNumber-alias": M.AlgebraicNumber(M.sqrt(3), [3, 1], alias="theta"),
    }


CASES = sorted(_ring_cases(sympy))


@pytest.mark.parametrize("name", CASES)
@pytest.mark.parametrize("printer", ["srepr", "latex"])
def test_polys_objects(name, printer):
    want = getattr(sympy, printer)(_ring_cases(sympy)[name])
    got = getattr(sympy_bela, printer)(_ring_cases(sympy_bela)[name])
    assert got == want


@pytest.mark.parametrize("printer", ["sstr", "pretty"])
def test_polynomial_print_hook_does_not_bind_to_its_class(printer):
    _ring, x, y = sympy_bela.ring("x,y", sympy_bela.ZZ)
    render = getattr(sympy_bela, printer)
    assert render(type(x)) == "<class 'sympy.polys.rings.PolyElement'>"
    assert render(x) == "x"
    assert render(3 * x + y**2) == "3*x + y**2"
    assert render({(1, 0): 1}) == "{(1, 0): 1}"
