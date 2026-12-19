"""expand(trig=True) and expand_trig against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

F = [
    "sin",
    "cos",
    "tan",
    "cot",
    "sec",
    "csc",
    "sinh",
    "cosh",
    "tanh",
    "coth",
    "sech",
    "csch",
]
A = [
    "x + y",
    "2*x",
    "3*x",
    "4*x",
    "5*x",
    "x + y + z",
    "2*x + y",
    "x - y",
    "x/2",
    "3*x/2",
    "-2*x",
    "x + 1",
    "2*x*y",
    "x",
    "6*x",
    "x + 2*y",
]
CASES = [f"expand({f}({a}), trig=True)" for f in F for a in A]
CASES += [f"expand_trig({f}({a}))" for f in F for a in A[:6]]
CASES += [
    "expand(sin(x + y)**2, trig=True)",
    "expand(cos(2*x) + sin(2*x)*x, trig=True)",
    "expand_trig(tan(x + y)*cos(2*x))",
    "expand(sin(sin(2*x)), trig=True)",
    "expand_trig(sin(2*x), deep=False)",
    "expand_trig(sinh(2*x + y))",
    "expand(exp(x + y)*sin(2*x), trig=True)",
    "expand_trig(cos(x + y + z + w))",
]


def run(M, c):
    ns = public(M, "__")
    ns.update({k: M.Symbol(k) for k in "xyzw"})
    try:
        return M.srepr(eval(c, ns))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
