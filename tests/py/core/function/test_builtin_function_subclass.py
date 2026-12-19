"""A Python subclass of a built-in function (`class R(Abs)`) is applied,
evaluated, differentiated and printed as in SymPy."""

import sympy
import sympy_bela.sympy as sympy_bela


def _abs_subclass(m):
    x = m.Symbol("x")
    r = m.Symbol("r", real=True)

    class R(m.Abs):
        pass

    return [
        str(R(x)),
        R(x).func.__name__,
        R(-2),
        str(R(2 * x)),
        str(R(-x)),
        type(R(2 * x)).__name__,
        R(x).subs(x, -3),
        R(x) == m.Abs(x),
        R(x).is_nonnegative,
        R(r).is_real,
        str(R(x).diff(x)),
        m.srepr(R(x)),
        str(R(m.Abs(x))),
        isinstance(R(x), m.Abs),
    ]


def test_abs_subclass_as_sympy():
    assert _abs_subclass(sympy_bela) == _abs_subclass(sympy)


def _sin_gamma_subclass(m):
    x = m.Symbol("x")

    class S2(m.sin):
        pass

    class G(m.gamma):
        pass

    return [
        str(S2(m.pi)),
        str(S2(-x)),
        str(S2(x).diff(x)),
        str(S2(x).rewrite(m.exp)),
        str(S2(x).series(x, 0, 4)),
        str(m.expand_trig(S2(2 * x))),
        str(S2(m.asin(x))),
        G(5),
        str(G(x).diff(x)),
        str(G(m.pi).evalf()),
        m.latex(G(x)),
        m.latex(G),
    ]


def test_sin_gamma_subclass_as_sympy():
    assert _sin_gamma_subclass(sympy_bela) == _sin_gamma_subclass(sympy)


def _printmethod(m):
    x = m.Symbol("x")

    class R(m.Abs):
        def _sympystr(self, printer):
            return f"foo({printer._print(self.args[0])})"

        def _latex(self, printer):
            return "bar"

    return m.sstr(R(x)), m.latex(R(x)), m.sstr(R(x) + 1)


def test_printmethod_as_sympy():
    assert _printmethod(sympy_bela) == _printmethod(sympy)
