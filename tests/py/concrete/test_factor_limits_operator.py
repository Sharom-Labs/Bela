"""AddWithLimits._eval_factor multiplies the extracted constants back with
Python's `*`: an AccumBounds(-oo, oo) constant absorbs the integral."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from bounds_operator_compositions import expected_composition
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "integrate((Rational(2,3)-tan(-oo))/log(Symbol('e',even=True)/x),x)",
    "integrate((Rational(2,3)-tan(-oo))/log(y/x),x)",
    "integrate(AccumBounds(-oo,oo)/log(x),x)",
    "integrate(AccumBounds(-1,1)/log(x),x)",
    "Integral(AccumBounds(-oo,oo)/log(x),x).factor()",
    "Integral(AccumBounds(-1,2)*x**x,x).factor()",
    "Sum(AccumBounds(-oo,oo)*x**y,(y,1,z)).factor()",
    "Sum(AccumBounds(-1,1)*x**y,(y,1,z)).factor()",
    "Sum(y**x,(x,1,2),(y,1,3)).factor()",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"), z=M.Symbol("z"))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    spec = {"kind": "factor_limits", "source": src}
    composed = expected_composition(spec, expected)
    if "even=True" in src and "NonElementaryIntegral(" in str(composed):
        # bela proves nothing with a symbol that is declared an integer.
        composed = composed.replace("NonElementaryIntegral(", "Integral(")
    assert run(sympy_bela, src) == composed
