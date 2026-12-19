"""``Expr.kind`` and ``sympy.core.kind`` against SymPy."""

import pytest
import sympy
import sympy.core.kind
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.core.kind as _bela_sympy_core_kind  # noqa: F401 - load the submodule
from module_namespace import public

CASES = [
    "x",
    "Symbol('n', commutative=False)",
    "Integer(2)",
    "Rational(1, 2)",
    "Float(1.5)",
    "pi",
    "E",
    "I",
    "oo",
    "zoo",
    "nan",
    "x + 1",
    "2*x*y",
    "x**2",
    "x**y",
    "exp(x)",
    "sin(x)",
    "f(x)",
    "Abs(x)",
    "Max(x, 1)",
    "Mod(x, 2)",
    "Derivative(f(x), x)",
    "Derivative(x**2, x, evaluate=False)",
    "Eq(x, 1)",
    "x > 1",
    "true",
    "And(x > 1, y < 2)",
    "Sum(x, (x, 1, 3))",
]


def run(M, src):
    ns = public(M, "__")
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"), f=M.Function("f"))
    return repr(eval(src, ns).kind)


@pytest.mark.parametrize("src", CASES)
def test_kind_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


def test_dispatcher():
    for M in (sympy_bela.core.kind, sympy.core.kind):
        number, undefined = M.NumberKind, M.UndefinedKind
        assert M.Kind() is M.Kind()
        d = M.KindDispatcher("d", commutative=True)
        assert d(number, number) is number
        assert d(number, undefined) is undefined
        assert repr(d) == "<dispatched d>"
