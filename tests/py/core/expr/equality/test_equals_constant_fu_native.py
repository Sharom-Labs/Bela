"""`Expr.equals`, the `is_constant` methods, `Basic.has_xfree`, `fu` with a
host `measure`, `MatrixBase.replace` and `Subs`'s
canonical renaming give SymPy's results, result types and errors."""

import pytest
from compat_imports import import_compat


def run(mod):
    S = import_compat(mod)
    fu_mod = __import__(f"{mod}.simplify.fu", fromlist=["fu"])
    fu, L = fu_mod.fu, fu_mod.L
    x, y, z = S.symbols("x y z")
    A, B = S.symbols("A B", commutative=False)
    f, F, G = S.Function("f"), S.Function("F"), S.Function("G")
    sin, cos, tan, cot, exp, sqrt = S.sin, S.cos, S.tan, S.cot, S.exp, S.sqrt
    i, X = S.Idx("i"), S.IndexedBase("X")
    out = []

    def t(label, fn):
        try:
            r = fn()
            out.append((label, repr(r) + " " + type(r).__name__))
        except Exception as e:  # noqa: BLE001 - every error is compared
            out.append((label, type(e).__name__ + ": " + str(e)))

    # equals
    t(3, lambda: (sqrt(2) + sqrt(3)).equals(sqrt(5 + 2 * sqrt(6))))
    t(4, lambda: (x + 1).equals(x, failing_expression=True))
    t(5, lambda: x.equals("x"))
    t(6, lambda: x.equals(None))
    t(7, lambda: x.equals(object()))
    t(8, lambda: (A * B - B * A).equals(0))
    t(9, lambda: (cos(x) ** 2 - S.Rational(1, 2) - cos(2 * x) / 2).equals(0))
    t(10, lambda: x.equals(S.Matrix([1])))
    t(11, lambda: (X[i] - X[i] + 1).equals(1))
    t(12, lambda: x.equals(S.MatrixSymbol("M", 1, 1)))
    t(13, lambda: (x + 1).equals(S.ImmutableSparseMatrix([[1]])))
    # is_constant
    t(20, lambda: x.is_constant())
    t(21, lambda: x.is_constant(x))
    t(23, lambda: x.is_constant("x"))
    t(24, lambda: (x + y).is_constant("x"))
    t(25, lambda: (x + y).is_constant(x, "q"))
    t(26, lambda: (x * A).is_constant(x))
    t(27, lambda: (A * B).is_constant())
    t(28, lambda: X[i].is_constant())
    t(29, lambda: (X[i] + x - x).is_constant(X[i]))
    t(30, lambda: (X[i] * x).is_constant(x))
    t(31, lambda: (x**y).is_constant(z))
    t(33, lambda: S.oo.is_constant())
    t(34, lambda: S.nan.is_constant(x))
    t(35, lambda: S.Rational(1, 2).is_constant(x))
    t(36, lambda: (exp(x) * exp(-x)).is_constant())
    t(37, lambda: (x**2).is_constant(simplify=False))
    t(38, lambda: S.Dummy("d").is_constant())
    # has_xfree
    t(50, lambda: x.has_xfree({x}))
    t(51, lambda: x.has_xfree([x]))
    t(52, lambda: x.has_xfree(frozenset([x])))
    t(53, lambda: S.Integral(x, (x, 0, 1)).has_xfree({x}))
    t(54, lambda: S.Integer(2).has_xfree({2}))
    t(55, lambda: S.Lambda(x, x + y).has_xfree({x, y}))
    # Subs: kept by as_dummy when its points hold none of its variables
    t(60, lambda: S.Subs(f(x), x, y).has_free(x))
    t(61, lambda: S.Subs(f(x), x, y).xreplace({x: S.Symbol("_0")}))
    t(62, lambda: S.Subs(f(x), x, y).as_dummy())
    t(63, lambda: S.Subs(sin(x), x, x).as_dummy())
    t(64, lambda: S.Subs(f(x) + y, (x,), (1,)).as_dummy())
    t(65, lambda: S.Integral(S.Subs(f(x), x, y), (y, 0, 1)).as_dummy())
    t(66, lambda: S.Subs(f(x, z), (x, z), (y, 1)).has_free(z))

    # fu with a host measure
    def meas(e):
        return S.count_ops(e)

    t(70, lambda: fu(tan(x) * cot(x) + sin(x) ** 2 + cos(x) ** 2, measure=meas))
    t(72, lambda: fu(cos(x) + sqrt(sin(x) ** 2), measure=lambda e: -S.count_ops(e)))
    t(
        73,
        lambda: fu(sin(x) ** 2 + cos(x) ** 2, measure=lambda e: (L(e), e.count_ops())),
    )
    t(74, lambda: fu(sin(x), measure=lambda e: object()))
    t(75, lambda: fu(sin(x) ** 2 + cos(x) ** 2, measure=lambda e: 1 / 0))
    t(76, lambda: S.trigsimp(sin(x) ** 4 - cos(x) ** 4, method="fu", measure=meas))
    t(77, lambda: S.trigsimp(sin(x), method="fu", foo=1))
    t(78, lambda: fu(S.Eq(sin(x) ** 2 + cos(x) ** 2, y), measure=meas))
    # MatrixBase.replace
    M = S.Matrix([[F(x), x], [y, F(y)]])
    t(80, lambda: M.replace(F, G))
    t(81, lambda: M.replace(F, G, map=True))
    t(82, lambda: S.ImmutableMatrix(M).replace(F, G))
    t(83, lambda: S.SparseMatrix(M).replace(F, G))
    t(84, lambda: M.replace(lambda e: e.is_Symbol, lambda e: 2 * e))
    t(85, lambda: S.Matrix([[x, 0]]).replace(lambda e: True, lambda e: 7))
    t(86, lambda: M.replace(F, 3))
    return out


_SYMPY = dict(run("sympy"))
_BELA = dict(run("sympy_bela"))


@pytest.mark.parametrize("label", sorted(_SYMPY))
def test_matches_sympy(label):
    assert _BELA[label] == _SYMPY[label]
