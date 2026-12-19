"""_peeloff_pi takes each term's a.coeff(pi), which is 0 for pi**1.0 (as_coefficient
would find 1): tan(pi**1.0) is not known to be zero."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "simplify(tan(pi**Float('1.0',5)))",
    "tan(pi**Float('1.0',5)).is_zero",
    "sin(pi**Float('1.0')).is_zero",
    "cot(pi**Float('1.0')+pi/2).is_zero",
    "tan(2*pi*x**0).is_zero",
    "tan(pi*Symbol('k',integer=True)).is_zero",
    "tan(pi*Symbol('k',integer=True)+pi**Float('1.0')).is_zero",
    "tan(x+pi)",
    "sin(pi**Float('1.0')+pi/2)",
    "cos(pi**Float('1.0')+pi)",
    "tan(pi**Float('1.0')+3*pi/2)",
    "tan(pi**2+pi)",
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
    assert run(sympy_bela, src) == expected
