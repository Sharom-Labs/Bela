"""Adjacent noncommuting powers combine in ``Mul`` only when the summed
exponent is not a sum (``is_Add``, which ``MatAdd`` is too): against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "exp(A)*exp(B)",
    "exp(A)*exp(B) - exp(B)*exp(A)",
    "isinstance(exp(A)*exp(B), exp)",
    "exp(A)*exp(A)",
    "exp(a)*exp(b)",
    "exp(a)*exp(a)",
    "a**2*a**3",
    "a**x*a**y",
    "exp(a)*exp(b) - exp(b)*exp(a)",
    "exp(x)*exp(y)",
]


def run(M, src):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        a=M.Symbol("a", commutative=False),
        b=M.Symbol("b", commutative=False),
        A=M.MatrixSymbol("A", 2, 2),
        B=M.MatrixSymbol("B", 2, 2),
    )
    try:
        v = eval(src, ns)
        if isinstance(v, bool):
            return repr(v)
        return M.srepr(v)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_nc_power_combine(src):
    assert run(sympy_bela, src) == run(sympy, src)
