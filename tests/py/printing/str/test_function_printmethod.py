"""str() of Function subclasses with their own _sympystr and precedence,
against SymPy's."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _classes(M):
    P = import_module(M.__name__ + ".printing.precedence").PRECEDENCE

    class LowF(M.Function):
        precedence = P["Mul"] - 5

        def _sympystr(self, printer):
            return f"{printer._print(self.args[0])} F {printer._print(self.args[1])}"

    class HighF(M.Function):
        precedence = P["Func"]

        def _sympystr(self, printer):
            return f"{printer._print(self.args[0])} F {printer._print(self.args[1])}"

    class PlainF(M.Function):
        def _sympystr(self, printer):
            return "plain"

    return LowF, HighF, PlainF


def _cases(M):
    x, y = M.symbols("x y")
    LowF, HighF, PlainF = _classes(M)
    return [
        f(x, y) * k for f in (LowF, HighF) for k in (1, 2, -2, x, -x, M.Rational(1, 3))
    ] + [
        PlainF(x) + 1,
        PlainF(x) ** 2,
        [LowF(x, y)],
        x + LowF(x, y),
        LowF(x, y) + 1,
        LowF(x, y) ** 2,
        M.sin(LowF(x, y)),
    ]


@pytest.mark.parametrize("i", range(len(_cases(sympy))))
def test_str(i):
    assert str(_cases(sympy_bela)[i]) == str(_cases(sympy)[i])
    assert sympy_bela.sstr(_cases(sympy_bela)[i]) == sympy.sstr(_cases(sympy)[i])


def test_repr():
    def run(M):
        x, y = M.symbols("x y")
        return repr(-2 * _classes(M)[0](x, y))

    assert run(sympy_bela) == run(sympy)
