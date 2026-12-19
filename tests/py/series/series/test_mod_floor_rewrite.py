"""``Mod``'s series and leading term go through ``self.rewrite(floor)``,
which rewrites every ``Mod`` in it (a ``Mod`` divisor too): against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from verified_sympy_bugs import corrected

CASES = [
    "series(Mod(7*x, Mod(-2/(3*pi), acosh(p))), x, 1, 3)",
    "series(Mod(7*x, Mod(-2, p)), x, 1, 3)",
    "series(Mod(7*x, p), x, 1, 3)",
    "series(Mod(x + Mod(y, p), p), x, 1, 3)",
    "series(Mod(x, Mod(y, p)), x, 0, 3)",
    "series(Mod(sin(x), Mod(-2, p)), x, 0, 3)",
    "Mod(x + 2, Mod(-2, p)).as_leading_term(x)",
    (
        "series(Mod((Piecewise((y, Eq(y, k)), (x, True))*dirichlet_eta(r)) + (k - 1 + r)*(-7*x),"
        " Mod(-2/(3*pi), acosh(p/x))), x, 1, 6)"
    ),
]


def run(M, src):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        p=M.Symbol("p", positive=True),
        k=M.Symbol("k", integer=True),
        r=M.Symbol("r", real=True),
    )
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.fixture(scope="module")
def modulo_references(stored_reference_store, request):
    answers = stored_reference_store.expected(
        "SymPy modulo and floor series, including the old punctured-series output",
        {"expressions": CASES},
        lambda: [run(sympy, src) for src in CASES],
        test=request.node.nodeid,
    )
    return dict(zip(CASES, answers, strict=True))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, modulo_references):
    expected = ("ok", modulo_references[src])
    if src == CASES[-1]:
        # The reference drops the parameter-only Piecewise coefficient once,
        # outside floor. A scoped reference algorithm audit independently
        # retains it; whole old/right outcomes are pinned, with no tolerance.
        expected = corrected(
            ("series.piecewise-punctured", "parameter-only-mod-series"), expected
        )
    assert ("ok", run(sympy_bela, src)) == expected


def test_sinc_modulo_series_does_not_freeze_a_symbolic_floor():
    x, y = sympy_bela.symbols("x y")
    expr = sympy_bela.Mod(sympy_bela.sinc(sympy_bela.exp(x)), y)
    with pytest.raises(NotImplementedError, match="symbolic rounding boundary"):
        sympy_bela.series(expr, x, 1, 2)
    at_boundary = sympy_bela.series(expr.subs(y, sympy_bela.sinc(sympy_bela.E)), x, 1, 2)
    center = sympy_bela.sin(sympy_bela.E) / sympy_bela.E
    assert at_boundary == center + (x - 1) * (
        sympy_bela.cos(sympy_bela.E) - center
    ) + sympy_bela.Order((x - 1) ** 2, (x, 1))


def test_modulo_series_keeps_conditional_vanishing_divisor_unresolved():
    x = sympy_bela.Symbol("x")
    k = sympy_bela.Symbol("k", integer=True)
    f = sympy_bela.Mod(1, sympy_bela.EulerGamma * sympy_bela.Piecewise((x, k >= 7), (1 / x, True)))
    with pytest.raises(NotImplementedError, match="conditional vanishing divisor"):
        f.nseries(x, 0, 3)
    shrinking = f.subs(k, 7).nseries(x, 0, 3)
    assert shrinking.getO() == sympy_bela.Order(x**3, x)
    assert shrinking.removeO() == sympy_bela.Mul(
        sympy_bela.EulerGamma, x, sympy_bela.AccumBounds(0, 1)
    )
    assert f.subs(k, 6).nseries(x, 0, 3).removeO() == 1
