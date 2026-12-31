"""`Subs` equality ignores the names of the substituted variables (SymPy's
`Subs._hashable_content`), and substitution into a `Derivative` keeps its
variables valid (`Derivative._eval_subs`), as in SymPy."""

import sympy
import sympy_bela.sympy as sympy_bela


def _subs_equalities(m):
    a, b, x, y, z = m.symbols("a b x y z")
    f = m.Function("f")
    S = m.Subs
    return [
        S(x * y, (x, y), (0, 1)) == S(x * z, (x, z), (0, 1)),
        # The point has one symbol twice.
        S(x - y, (x, y), (a, a)) == S(x - y, (x, y), (b, b)),
        S(x - y, (x, y), (a, a)) == S(x - y, (x, y), (a, b)),
        S(x, x, 0) == S(x, x, 1),
        S(y, x, 0) == S(y, z, 0),
        S(y, x, 0) == S(y, x, 1),
        S(x + 1, x, 0) == S(y + 1, y, 0),
        2 * S(x, x, 0) == 2 * S(y, y, 0),
        len({S(x, x, 0), S(x, x, 0)}),
        m.srepr(S(y, y, 0)),
        str(S(x + y, x, 0).args),
        str(f(x).series(x, 1, 2)),
    ]


def test_subs_equality_as_sympy():
    assert _subs_equalities(sympy_bela) == _subs_equalities(sympy)


def _derivative_subs(m):
    x = m.Symbol("x")
    f, g = m.symbols("f g", cls=m.Function)
    e = m.Subs(m.Derivative(g(x) ** 2, g(x), x), g(x), m.exp(x))
    return [
        str(f(g(x)).diff(x).subs(g, m.Lambda(x, 2 * x))),
        str(m.Derivative(g(x), g(x)).subs(g, m.cos)),
        str(m.Derivative(g(x), g(x)).subs(g, f)),
        str(e.doit(deep=False)),
        str(e.doit()),
        str(m.Derivative(1 + x**3, (x, x)).subs(x, 0)),
        str(m.Derivative(x**3, (x, x)).subs(x, 2)),
    ]


def test_derivative_subs_as_sympy():
    assert _derivative_subs(sympy_bela) == _derivative_subs(sympy)
