"""Pow._eval_nseries against SymPy: each term is ``terms[e1]*inco*x**ex``
built left to right, so a number times a sum distributes (``3*(y + 1)``
is ``3*y + 3``) before the power of x joins."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "((x + y + 1)**2).nseries(x, 0, 3)",
    "((x + y + 1)**3).nseries(x, 0, 4)",
    "((o + x + 1)**2).nseries(x, 0, 3)",
    "((x + 2)**2).nseries(x, 0, 3)",
    "((x + y)**2).nseries(x, 0, 3)",
    "((x + 2*y)**3).nseries(x, 0, 4)",
    "((x + y + 1)**-1).nseries(x, 0, 3)",
    "((sin(x) + y + 1)**2).nseries(x, 0, 3)",
    "((x + y + 1)**2).series(x, 0, 3)",
]


def run(M, src):
    ns = dict(vars(M))
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"), o=M.Symbol("o", odd=True))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
