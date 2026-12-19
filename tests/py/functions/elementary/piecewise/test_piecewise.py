"""Piecewise and ExprCondPair against SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from inequality_display import display_expected
from module_namespace import public

CASES = [
    "Piecewise((x, x > 0), (0, True))",
    "Piecewise((x, x > 0))",
    "Piecewise((x, x > 0), (y, x > 0), (1, True))",
    "Piecewise((x, x > 0), (x, x < -1), (1, True))",
    "Piecewise((2*x, 2*x - 1 > 0), (1, True))",
    "Piecewise((x, True))",
    "Piecewise((x, False), (1, True))",
    "Piecewise((x, False))",
    "Piecewise()",
    "Piecewise((x, x > 0), (x, x <= 0))",
    "Piecewise((1, x < 0), (2, x < 1), (3, True))",
    "Piecewise((1, x < 0), (2, x >= 0))",
    "Piecewise((1, x < 0), (2, x < 0), (3, True))",
    "Piecewise((1, -x > 0), (0, True))",
    "Piecewise((1, 3*x + 6 < 0), (0, True))",
    "Piecewise((1, -2*x + 4 >= 0), (0, True))",
    "Piecewise((1, Eq(x, 0)), (0, True))",
    "Piecewise((1, Ne(x, 0)), (0, True))",
    "Piecewise((1, Eq(2*x, 4)), (0, True))",
    "Piecewise((1, And(x > 0, x < 1)), (0, True))",
    "Piecewise((1, Or(x < 0, x > 1)), (0, True))",
    "Piecewise((1, x < 0), (2, And(x >= 0, x < 1)), (3, True))",
    "Piecewise((1, x < 0), (2, And(x > 0, x < 1)), (3, True))",
    "Piecewise((1, x <= 0), (2, And(x > 0, x < 1)), (3, True))",
    "Piecewise((1, x > 0), (1, x < -1), (0, True))",
    "Piecewise((x, x > 0), (-x, True))",
    "Piecewise((x, p > 0), (0, True))",
    "Piecewise((x, n > 0), (0, True))",
    "Piecewise((x, y > 0), (0, True))",
    "Piecewise((Piecewise((1, x > 0), (2, True)), x > 0), (3, True))",
    "Piecewise((Piecewise((1, y > 0), (2, True)), x > 0), (3, True))",
    "Piecewise((x, x > 0), (0, True)).diff(x)",
    "Piecewise((x**2, x > 0), (sin(x), True)).diff(x)",
    "Piecewise((x, x > 0), (0, True))**2",
    "Piecewise((x, x > 0), (0, True))*2",
    "Piecewise((x, x > 0), (0, True)) + 1",
    "Piecewise((x, x > 0), (0, True)).subs(x, 2)",
    "Piecewise((x, x > 0), (0, True)).subs(x, -2)",
    "Piecewise((x, x > 0), (0, True)).subs(x, y)",
    "Piecewise((x, x > y), (0, True)).subs(y, 1)",
    "Piecewise((x, x > 0), (0, True)).is_real",
    "Piecewise((p, x > 0), (q, True)).is_positive",
    "Piecewise((p, x > 0), (n, True)).is_positive",
    "Piecewise((i, x > 0), (j, True)).is_integer",
    "Piecewise((x, x > 0), (0, True)).args",
    "Piecewise((x, x > 0), (0, True)).args[0]",
    "Piecewise((x, x > 0), (0, True)).args[0].expr",
    "Piecewise((x, x > 0), (0, True)).args[0].cond",
    "Piecewise((x, x > 0), (0, True)).func",
    "Piecewise((x, x > 0), (0, True)).free_symbols",
    "Piecewise((pi, x > 0), (E, True)).evalf()",
    "Piecewise((pi, x > 0), (E, True)).n(5)",
    "conjugate(Piecewise((x, x > 0), (I, True)))",
    "Piecewise((x, x > 0), (0, True), evaluate=False)",
    "Piecewise((x, x > 0), (x, x <= 0), evaluate=False)",
    "Piecewise((x, True), evaluate=False)",
    "ExprCondPair(x, x > 0)",
    "ExprCondPair(x, True)",
    "ExprCondPair(x, 1)",
    "ExprCondPair(x, 2)",
    "ExprCondPair(x, y)",
    "str(ExprCondPair(x, x > 0))",
    "Piecewise((1, x > 2), (2, x > 1), (3, x > 0), (4, True))",
    "Piecewise((1, x > 1), (2, x > 2), (3, True))",
    "Piecewise((1, x > 0), (2, True)).subs(x, oo)",
    "Piecewise((x, x < 1), (x**2, x < 2), (x**3, True)).subs(x, Rational(3, 2))",
    "Abs(Piecewise((x, x > 0), (-x, True)))",
    "Piecewise((1, Eq(x, 0)), (2, Ne(x, 0)))",
    "Piecewise((1, x >= 0), (2, x < 0))",
    "Piecewise((1, x > 0), (2, x <= 0), (3, True))",
    "Piecewise((x, (x > 0) & (y > 0)), (0, True))",
    "Piecewise((x, (x > 0) | (y > 0)), (0, True))",
    "Piecewise((x, ~(x > 0)), (0, True))",
    "Piecewise((x, x > 0), (y, x > 0) & (y > 0), (0, True))",
    "Piecewise((1, x < 1), (1, x > 2), (1, True))",
    "Piecewise((sqrt(x), x > 0), (0, True)).diff(x)",
]

# ITE, piecewise_fold, and a Piecewise in a condition (folded out and
# written with ITE).
CASES += [
    "ITE(a, b, c)",
    "ITE(true, b, c)",
    "ITE(false, b, c)",
    "ITE(a, b, b)",
    "ITE(a, true, false)",
    "ITE(a, false, true)",
    "ITE(x < 1, b, c)",
    "ITE(x < 1, x > 2, c)",
    "ITE(Eq(a, True), b, c)",
    "ITE(Ne(a, True), b, c)",
    "ITE(Eq(a, False), b, c)",
    "ITE(Eq(x, 1), b, c)",
    "ITE(1, b, c)",
    "ITE(0, b, c)",
    "ITE(a, b)",
    "ITE(a, b, c, evaluate=False)",
    "ITE(true, b, c, evaluate=False)",
    "str(ITE(a, b, c))",
    "ITE(a, b, c).args",
    "ITE(a, b, c).to_nnf()",
    "Not(ITE(a, b, c)).to_nnf()",
    "Not(ITE(a, b, c))",
    "ITE(a, b, c).rewrite(Piecewise)",
    "ITE(x > 0, x < 2, y > 1).rewrite(Piecewise)",
    "And(ITE(a, b, c), x > 1)",
    "ITE(a, b, c).subs(a, True)",
    "ITE(a, b, c).free_symbols",
    "piecewise_fold(x + 1)",
    "piecewise_fold(Piecewise((x, x < 0), (1, True)) + 1)",
    "piecewise_fold(2*Piecewise((x, x < 0), (1, True)))",
    "piecewise_fold(Piecewise((x, x < 0), (1, True)) + Piecewise((y, x < 0), (2, True)))",
    "piecewise_fold(Piecewise((x, x < 0), (1, True)) * Piecewise((y, x < 0), (2, True)))",
    "piecewise_fold(Piecewise((x, x < 0), (1, True)) * Piecewise((y, y < 0), (2, True)))",
    "piecewise_fold(Piecewise((x, x < 0), (1, True)) + Piecewise((y, y < 0), (2, True)) + x)",
    "piecewise_fold(sin(Piecewise((x, x < 0), (1, True))))",
    "piecewise_fold(atan2(Piecewise((x, x < 0), (1, True)), y))",
    "piecewise_fold(Piecewise((x, x < 0), (1, True))**2)",
    "piecewise_fold(2**Piecewise((x, x < 0), (1, True)))",
    "piecewise_fold(Piecewise((Piecewise((x, y < 0), (y, True)), x < 0), (1, True)))",
    "piecewise_fold(Piecewise((Piecewise((x, y < 0), (y, True)) + 1, x < 0), (1, True)))",
    "piecewise_fold(Piecewise((x, x < 0), (1, True)) < 1)",
    "piecewise_fold(Eq(Piecewise((x, x < 0), (1, True)), y))",
    "piecewise_fold(Piecewise((x, x < 0), (1, True)) + Piecewise((y, x < 0), (2, True)), evaluate=None)",
    "piecewise_fold(Piecewise((x, x < 0), (1, True)) + Piecewise((y, x < 0), (2, True)), evaluate=False)",
    "piecewise_fold(Piecewise((x, x < 0), (1, True)) * Piecewise((y, y < 0), (2, True)), evaluate=None)",
    "piecewise_fold(Piecewise((x, x < 0), (x, True)) + y, evaluate=None)",
    "piecewise_fold(Piecewise((x, x < 0), (1, x < 2)) + Piecewise((y, y > 0), (3, True)))",
    "piecewise_fold(Piecewise((x, x < 0), (1, x < 2)) + Piecewise((y, x < 0), (3, x < 2)))",
    "piecewise_fold(Piecewise((x, x < 0), (1, True)).diff(x) + Piecewise((x, x < 0), (1, True)))",
    "Piecewise((1, Piecewise((x, x < 0), (-x, True)) < 1), (0, True))",
    "Piecewise((1, Piecewise((w, w >= 0), (-w, True)) < 1), (0, True))",
    "Piecewise((1, Piecewise((x, x < 0), (y, True)) > 2), (0, True))",
    "Piecewise((1, Piecewise((x, x < 0), (y, True)) > 2))",
    "Piecewise((1, Piecewise((x, x < 0), (x, x > 0)) > 2), (0, True))",
    "Piecewise((1, Piecewise((x, x < 0), (2*x, x >= 0)) > 2), (0, True))",
    "Piecewise((1, Piecewise((x, x < 0), (2*x, x >= 0)) > 2))",
    "Piecewise((1, Piecewise((x, x < 1), (2*x, x > 3)) > 2), (0, True))",
    "Piecewise((1, Piecewise((x, x < 0), (x**2, True)) > 2), (0, True))",
    "Piecewise((1, Piecewise((x, y < 0), (2, True)) > 1), (0, True))",
    "Piecewise((1, And(Piecewise((x, x < 0), (1, True)) > -1, y > 0)), (0, True))",
    "ExprCondPair(1, Piecewise((x, x < 0), (1, True)) < 1)",
    "Piecewise((1, y < 0), (0, True)).subs(y, Piecewise((x, x < 0), (1, True)))",
    "Piecewise((p, x < 0), (q, x >= 0)).rewrite(ITE)",
    "Piecewise((a, x < 0), (b, x >= 0)).rewrite(ITE)",
    "Piecewise((a, x < 0), (b, True)).rewrite(ITE)",
    "Piecewise((a, x < 0), (b, x > 1)).rewrite(ITE)",
    "Piecewise((a, x < 0), (b, y > 1)).rewrite(ITE)",
    "Piecewise((a, x < 0), (b, y > 1), (c, True)).rewrite(ITE)",
    "Piecewise((a, Or(x < 0, x > 2)), (b, (x >= 0) & (x <= 2))).rewrite(ITE)",
    "Piecewise((a, Eq(x, 0)), (b, Ne(x, 0))).rewrite(ITE)",
    "Piecewise((a, x < 1), (b, x > 1), (c, Eq(x, 1))).rewrite(ITE)",
    "Piecewise((a, x <= 1), (b, x >= 1)).rewrite(ITE)",
    "Piecewise((a, x < 1), (b, x > 1)).rewrite(ITE)",
    "Piecewise((a, x < oo), (b, True)).rewrite(ITE)",
    "Piecewise((a, x > Rational(1, 2)), (b, x <= Rational(1, 2))).rewrite(ITE)",
    "Piecewise((a, 2*x + 1 > 0), (b, x < 0)).rewrite(ITE)",
    "Piecewise((1, x < 0), (b, True)).rewrite(ITE)",
    "Piecewise((x, x < 0), (b, True)).rewrite(ITE)",
    "Piecewise((x, x < 0), (1, True)).doit()",
    "Heaviside(Abs(w) - 1).rewrite(Piecewise)",
    "Heaviside(Max(x, y)).rewrite(Piecewise)",
    "Heaviside(Min(x, y, z) - 1).rewrite(Piecewise)",
    "Heaviside(sign(w)).rewrite(Piecewise)",
    "Heaviside(DiracDelta(x)).rewrite(Piecewise)",
    "Piecewise((1, Min(x, 2) > 1), (0, True)).rewrite(Piecewise)",
    "Max(x, y).rewrite(Piecewise)",
    "Abs(w).rewrite(Piecewise)",
]

# Piecewise._eval_subs and doit
CASES += [
    "Piecewise((1, x > 1), (x, x > 0)).subs(x, -1)",
    "Piecewise((1/x, x > 1), (x, True)).subs(x, 0)",
    "Piecewise((x, x < 1), (x**2, x > 0), (y, True)).subs(x, y)",
    "Sum(y**x, (x, -1, oo)).doit().doit()",
    "Piecewise((x, x < 1), (Integral(2*x), -1 <= x)).doit()",
    "Piecewise((x, x < 1), (Integral(2*x), -1 <= x)).doit(deep=False)",
]


def run(M, c):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        p=M.Symbol("p", positive=True),
        q=M.Symbol("q", positive=True),
        n=M.Symbol("n", negative=True),
        i=M.Symbol("i", integer=True),
        j=M.Symbol("j", integer=True),
        z=M.Symbol("z"),
        w=M.Symbol("w", real=True),
        a=M.Symbol("a"),
        b=M.Symbol("b"),
        c=M.Symbol("c"),
    )
    piecewise = importlib.import_module(f"{M.__name__}.functions.elementary.piecewise")
    ns["ExprCondPair"] = piecewise.ExprCondPair
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, tuple):
        return repr(tuple(M.srepr(a) for a in v))
    if isinstance(v, (set, frozenset)):
        return repr(sorted(str(a) for a in v))
    if isinstance(v, (bool, type(None), str, type)):
        return repr(v) if not isinstance(v, type) else v.__name__
    return M.srepr(v) + " | " + str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == display_expected(__name__, run(sympy, src))


def test_roots_quartic_piecewise():
    for M in (sympy, sympy_bela):
        x, a = M.symbols("x a")
        r = M.roots(x**4 + 2 * x**3 + a * x + 1, x)
        assert all(isinstance(k, M.Piecewise) for k in r)
    x, a = sympy_bela.symbols("x a")
    sx, sa = sympy.symbols("x a")
    ours = [sympy_bela.srepr(k) for k in sympy_bela.roots(x**4 + 2 * x**3 + a * x + 1, x)]
    theirs = [sympy.srepr(k) for k in sympy.roots(sx**4 + 2 * sx**3 + sa * sx + 1, sx)]
    assert ours == theirs


def test_infinite_piecewise_branch_survives_real_imag_decomposition():
    import sympy_bela.sympy as m

    x = m.Symbol("x")
    k = m.Symbol("k", integer=True)
    expr = m.Piecewise((3, m.Eq(x, x + k - m.S.Half)), (0, True))
    real, imag = expr.as_real_imag()
    assert (real.xreplace({x: m.oo, k: m.S.Zero}), imag) == (3, 0)
    assert real.xreplace({x: m.S.One, k: m.S.Zero}) == 0
