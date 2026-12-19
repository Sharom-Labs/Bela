"""gosper_sum when substituting the limits gives nan: the limits of the
antidifference are taken instead, as in SymPy."""

import pytest
import sympy
import sympy.concrete.gosper
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.concrete.gosper as _bela_sympy_concrete_gosper  # noqa: F401 - load the submodule
from module_namespace import public

CASES = [
    "gosper_sum(n*(n + a + b)*a**n*b**n/(factorial(n + a)*factorial(n + b)), (n, 0, m))",
    "gosper_sum(n*(n + a + b)*a**n*b**n/(factorial(n + a)*factorial(n + b)), (n, 1, m))",
    "gosper_sum(k*factorial(k), (k, 0, n))",
]


def run(M, src):
    ns = public(M)
    ns["gosper_sum"] = M.concrete.gosper.gosper_sum
    ns.update(
        a=M.Symbol("a", positive=True),
        b=M.Symbol("b", positive=True),
        n=M.Symbol("n", integer=True),
        m=M.Symbol("m", integer=True),
        k=M.Symbol("k", integer=True),
    )
    try:
        r = eval(src, ns)
        return None if r is None else M.srepr(r)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_gosper_limits(src):
    assert run(sympy_bela, src) == run(sympy, src)
