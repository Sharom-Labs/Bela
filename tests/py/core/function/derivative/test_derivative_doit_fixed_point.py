"""``Derivative.doit`` evaluates its expression and compares the new
derivative with itself as it was: when evaluation alternates two forms of
an argument (``-104*z - 8`` and ``-8*(13*z + 1)``) the recursion still ends,
as in SymPy. SymPy's outcomes come from the reference-only cache."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "Derivative(assoc_legendre(y, 1, -104*z - 8), (y, 2)).doit()",
    "Derivative(assoc_legendre(y, 1, -8*z - 8), (y, 3)).doit()",
    "Derivative(legendre(y, -6*z + 2), (y, 2)).doit()",
    "str(Derivative(assoc_legendre(y, 1, -104*z - 8), y, z).doit())",
    "Derivative(assoc_legendre(y, 1, -104*z - 8), y).doit()",
    "str(series(assoc_legendre(r*exp(x)/16 - (x - 7)*GoldenRatio, 1, -104*x - 8), x, 0, 4))",
    (
        "str(series(assoc_legendre(-r*exp(x)/16 - (x - 7)*GoldenRatio, 1,"
        " -2/S.Half**2 - 104*x), x, 0, 6))"
    ),
]


def run(M, src):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"), y=M.Symbol("y"), z=M.Symbol("z"), r=M.Symbol("r", real=True)
    )
    try:
        v = eval(src, ns)
        return v if isinstance(v, str) else M.srepr(v)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
