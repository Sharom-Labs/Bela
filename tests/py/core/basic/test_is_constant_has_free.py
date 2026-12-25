"""``Expr.is_constant`` (simplifying, sampling values and differentiating,
as SymPy does) and ``has_free`` (which doesn't look inside bound
variables): against SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "(a*cos(x)**2 + a*sin(x)**2 - a).is_constant(simplify=False)",
    "((x - 1)/(1 - x)).is_constant()",
    "((x - 1)/(1 - x)).is_constant(simplify=False)",
    "(cos(x)**2 + sin(x)**2).is_constant()",
    "(x + y - y).is_constant(x)",
    "(x*y/y).is_constant(y)",
    "Integral(x, (x, 1, y)).has_free(x)",
    "Integral(x*y, (x, 1, 2)).has_free(y)",
    "Integral(x*y, (x, 1, 2)).has_free(x*y)",
    "Sum(x*y, (x, 1, z)).has_free(z)",
    "Lambda(x, x + y).has_free(x)",
    "Lambda(x, x + y).has_free(y)",
    "(x + Integral(x, (x, 0, 1))).has_free(x)",
    "(y + Integral(x, (x, 0, 1))).has_free(x)",
    "(x + 1 + y + Integral(x, (x, 0, 1))).has_free(x + 1)",
    "(2 + 3*x*y + Integral(x, (x, 0, 1))).has_free(3*x)",
    "(y + Integral(x, (x, 0, 1))).has_free(Integral)",
]


def run(M, src):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        z=M.Symbol("z"),
        a=M.Symbol("a"),
        n=M.Symbol("n"),
        z1=M.Symbol("z1", zero=True),
        z2=M.Symbol("z2", zero=True),
        f=M.Function("f"),
    )
    if M is sympy:
        # bela draws its sample points as SymPy does after seed(0)
        importlib.import_module("sympy.core.random").seed(0)
    try:
        v = eval(src, ns)
        if isinstance(v, (bool, type(None))):
            return repr(v)
        return M.srepr(v)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_is_constant_has_free(src):
    assert run(sympy_bela, src) == run(sympy, src)


def test_is_constant_with_counterexample():
    x = sympy_bela.Symbol("x")
    e = sympy_bela.sqrt(x**2) - x
    assert (e.subs(x, 0), e.subs(x, -1)) == (0, 2)
    assert e.is_constant(simplify=False, failing_number=True) is False
