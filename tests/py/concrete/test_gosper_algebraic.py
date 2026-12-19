"""gosper_sum with algebraic or imaginary coefficients: SymPy's
gosper_normal works over the domain the coefficients build (EX here)."""

import pytest
import sympy
import sympy.concrete.gosper
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.concrete.gosper as _bela_sympy_concrete_gosper  # noqa: F401 - load the submodule
from module_namespace import public

CASES = [
    "gosper_sum(n**2 + sqrt(2), (n, 0, m))",
    "gosper_sum(n*I + 1, (n, 0, m))",
    "gosper_sum(sqrt(3)*n, (n, 0, m))",
    "gosper_sum(2**n*sqrt(5), (n, 0, m))",
    "gosper_sum((n + sqrt(2))*factorial(n), (n, 0, m))",
]


def run(M, src):
    ns = public(M)
    ns["gosper_sum"] = M.concrete.gosper.gosper_sum
    ns.update(
        n=M.Symbol("n", integer=True, nonnegative=True),
        m=M.Symbol("m", integer=True, nonnegative=True),
    )
    try:
        r = eval(src, ns)
        return None if r is None else M.srepr(r)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_gosper_algebraic(src):
    assert run(sympy_bela, src) == run(sympy, src)
