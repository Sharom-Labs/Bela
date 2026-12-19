"""Gosper sums whose denominator has a symbolic power of a free symbol:
SymPy's solve inverts b**x = 0 to b = 0**(1/x) for the Piecewise case."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Sum(i/a**i, (i, 0, n))",
    "Sum(i**2*z**(-i), (i, 0, n))",
    "Sum(i*p**(n - i), (i, 0, n))",
    "Sum(i*a**(k - i), (i, 0, k))",
    "Sum(i*a**(-i), (i, 1, k))",
    "Sum(i*(a + 1)**(-i), (i, 0, n))",
    "Sum(i*(z**(n - i) - b**(n - i))/(z - b), (i, 0, n))",
]


def run(M, src):
    ns = public(M)
    ns.update(
        i=M.Symbol("i", integer=True),
        n=M.Symbol("n", integer=True),
        k=M.Symbol("k", positive=True, integer=True),
        a=M.Symbol("a"),
        b=M.Symbol("b", zero=False),
        p=M.Symbol("p", positive=True),
        z=M.Symbol("z", zero=False),
    )
    try:
        return M.srepr(eval(src, ns).doit())
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_power_denominator_piecewise(src):
    assert run(sympy_bela, src) == run(sympy, src)
