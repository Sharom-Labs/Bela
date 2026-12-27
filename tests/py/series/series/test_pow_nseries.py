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


@pytest.mark.parametrize("power,offset", [(2, 3), (4, 2)])
def test_even_root_expands_on_its_local_positive_branch(power, offset):
    s = sympy_bela
    x = s.Symbol("x")
    u = s.sin(x) - offset
    root = (u**power)**s.Rational(1, power)
    # u is negative near zero. The real principal root is -u there.
    assert root.nseries(x, 0, 4).removeO().expand() == offset - x + x**3 / 6
    assert s.limit((root - offset) / x, x, 0) == -1
    assert s.limit(((x**power) ** s.Rational(1, power) - 1), x, -1) == 0
