"""Under ``evaluate(False)`` an Integral or Sum keeps ``orientation*function``
as an unevaluated ``Mul`` (``Integral(1*x, x)``); a Product does not; and a
matrix stays the argument of ``adjoint``/``transpose``, as in SymPy."""

import sympy
import sympy_bela.sympy as sympy_bela


def _behavior(m):
    x, k, c = m.symbols("x k c")
    out = []
    with m.evaluate(False):
        for f in (x, 1, m.S(2), m.Rational(1, 2), x + 1):
            out.append(m.srepr(m.Integral(f, x)))
            out.append(m.srepr(m.Integral(f, (x, 1, 0))))
            out.append(m.srepr(m.Sum(f, (k, 1, 3))))
            out.append(m.srepr(m.Product(f, (k, 1, 3))))
        out.append(m.srepr(m.Integral(m.Integral(c, x), k)))
        M = m.Matrix([[1, 2], [3, 4]])
        out.append(m.srepr(m.adjoint(M)))
        out.append(m.srepr(m.transpose(M)))
    out.append(m.srepr(m.Integral(x, (x, 1, 0))))
    out.append(repr(m.adjoint(m.Matrix([[1, m.I]]))))
    return out


def test_unevaluated_orientation_as_sympy():
    assert _behavior(sympy_bela) == _behavior(sympy)
