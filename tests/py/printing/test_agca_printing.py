"""pretty, LaTeX and srepr of ``sympy.polys.agca`` objects and the old
polynomial rings against SymPy's: free modules, submodules, ideals,
quotient rings and modules, homomorphisms and finite extensions."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _cases(M):
    agca = __import__(f"{M.__name__}.polys.agca", fromlist=["homomorphism"])
    ext = __import__(
        f"{M.__name__}.polys.agca.extensions", fromlist=["FiniteExtension"]
    )
    QQ = M.QQ
    x, y = M.symbols("x y")
    R = QQ.old_poly_ring(x, y)
    F = R.free_module(2)
    S = F.submodule([x, y], [1, x**2])
    Q = F / S
    R1 = QQ.old_poly_ring(x)
    QR = R1 / [x**2 + 1]
    A = ext.FiniteExtension(M.Poly(x**2 + 1, x))
    return {
        "ring": R,
        "ring-ilex": QQ.old_poly_ring(x, y, order="ilex"),
        "ring-nested": QQ.frac_field(x).old_poly_ring(y),
        "free": F,
        "free-one-gen": R1.free_module(2),
        "sub": S,
        "ideal": R.ideal(x**2, y),
        "quotient-module": Q,
        "subquotient": Q.submodule([1, x**3 / 2], [2, y]),
        "quotient-ring": QR,
        "quotient-ring-elem": QR.one + QR.convert(x),
        "hom": agca.homomorphism(
            R1.free_module(2), R1.free_module(2), [[1, x], [0, 2]]
        ),
        "hom-quotient": agca.homomorphism(
            R1.free_module(1), R1.free_module(1) / [[x]], [0]
        ),
        "extension": A,
        "extension-elem": A.generator + 3,
    }


PRETTY = [
    "ring",
    "ring-ilex",
    "free",
    "free-one-gen",
    "sub",
    "ideal",
    "quotient-module",
    "quotient-ring",
]
PRETTY += ["quotient-ring-elem", "hom", "hom-quotient"]
LATEX = PRETTY + ["subquotient"]
SREPR = ["ring", "ring-nested", "extension", "extension-elem"]


def _check(printer, name, **kw):
    want = getattr(sympy, printer)(_cases(sympy)[name], **kw)
    got = getattr(sympy_bela, printer)(_cases(sympy_bela)[name], **kw)
    assert got == want


@pytest.mark.parametrize("name", PRETTY)
@pytest.mark.parametrize("unicode", [True, False])
def test_pretty(name, unicode):
    _check("pretty", name, use_unicode=unicode)


@pytest.mark.parametrize("name", LATEX)
def test_latex(name):
    _check("latex", name)


@pytest.mark.parametrize("name", SREPR)
def test_srepr(name):
    _check("srepr", name)


def test_real_field_precision():
    for M in (sympy, sympy_bela):
        assert M.RR.has_default_precision
        assert not M.RealField(prec=100).has_default_precision
    assert sympy_bela.pretty(sympy_bela.RealField(prec=100)) == sympy.pretty(
        sympy.RealField(prec=100)
    )


def test_ndimarray_constructor():
    for args in [(1.0,), ([1.0, 2.0],), ([], (0, 1))]:
        got, want = sympy_bela.NDimArray(*args), sympy.NDimArray(*args)
        assert type(got).__name__ == type(want).__name__
        assert sympy_bela.sstr(got) == sympy.sstr(want)
