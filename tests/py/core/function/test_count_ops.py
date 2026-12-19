"""count_ops against SymPy (plain and visual)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "x", "x + y", "x - y", "-x - y", "-x + y", "x*y", "x/y", "2*x", "-2*x", "x/2", "-x/2",
    "x**2", "x**-1", "1/x", "sin(x)", "exp(x)", "E", "E**x", "sin(x)**2 + cos(x)**2",
    "(x + y)**2/(x - 1)", "f(x)", "Derivative(f(x), x)", "Max(x, y, z)", "Rational(1,2)", "-1",
    "1", "2.5", "-2.5*x", "x*y*z", "x**y", "sqrt(x)", "Abs(x)", "Eq(x, y)", "x < y",
    "Piecewise((x, x > 0), (0, True))", "log(x)/log(y)", "-x*y/z", "(x+1)/(x-1) + 2",
    "x - 2*y + 3*z", "-x - 2*y", "sin(cos(x))*exp(-x)", "[x, x + y]", "{x: x + y}", "I",
    "2*I*x", "pi*x/2",
]  # fmt: skip


def run(M, c, visual):
    ns = public(M)
    ns.update({n: M.Symbol(n) for n in "xyz"})
    ns["f"] = M.Function("f")
    return str(M.count_ops(eval(c, ns), visual=visual))


@pytest.mark.parametrize("visual", [False, True])
@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, visual):
    assert run(sympy_bela, src, visual) == run(sympy, src, visual)
