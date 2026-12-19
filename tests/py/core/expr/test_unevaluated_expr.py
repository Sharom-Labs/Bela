"""`UnevaluatedExpr`: held apart from the expressions around it, released
by `doit`, and printed as its argument, as in SymPy."""

import sympy
import sympy_bela.sympy as sympy_bela


def _behavior(m):
    U = m.UnevaluatedExpr
    q, r = m.symbols("q r", real=True)
    x = m.Symbol("x")
    u = U(q + r)
    he = U(1 / x)
    return [
        (u.is_real, u.is_commutative, U(2).is_number),
        str(abs(m.exp(q + u))),
        m.srepr(u),
        str(u + u),
        str(u * u),
        u - u,
        str(u.diff(q)),
        str(u.subs(q, 1)),
        m.pretty(he * x),
        str((he * he * x).args),
    ]


def test_unevaluated_expr_as_sympy():
    assert _behavior(sympy_bela) == _behavior(sympy)
