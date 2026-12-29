"""The printing order of a sum's numeric terms follows SymPy's `as_terms`:
a number is a coefficient of its `complex()` value (`inf` for one that
evaluates to `oo` or overflows), else a generator."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

TERMS = [
    "besseli(zoo, 0)",
    "lowergamma(-1, 1)",
    "exp(Integer(18446744073709551617))",
    "Integer(18446744073709551617)",
    "gamma(oo*I)",
    "atan(oo*I)",
    "Si(oo*I)",
    "besselj(oo, 1)",
    "Ei(-oo*I)",
    "lowergamma(oo, 2)",
    "pi",
    "sqrt(2)",
    "x",
]
OTHERS = ["1", "x", "sqrt(3)*I", "-2"]


def _run(m, a, b):
    ns = public(m)
    ns["x"] = m.Symbol("x")
    e = m.Add(eval(a, ns), eval(b, ns))
    return m.srepr(e), str(e)


@pytest.mark.parametrize("a", TERMS)
@pytest.mark.parametrize("b", OTHERS)
def test_order_as_sympy(a, b):
    if a in {"besselj(oo, 1)", "Ei(-oo*I)", "lowergamma(oo, 2)"} and b != "x":
        # SymPy's evaluation raises. The value is NaN, which comes last.
        assert _run(sympy_bela, a, b)[1] == f"{b} + {a}"
        return
    assert _run(sympy_bela, a, b) == _run(sympy, a, b)
