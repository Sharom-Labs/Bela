"""Function._eval_evalf converts its arguments with _to_mpmath, whose
fallback takes ``v.as_real_imag()`` of the argument's ``_eval_evalf``: a
symbolic value can still have numeric parts (``2.0**(x - oo)`` has 0, 0)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "cos(2**(x-oo)).evalf()",
    "cos(2**(x-oo)).evalf(50)",
    "sin(zoo**(x-1)).evalf(2)",
    "exp(2**(x-oo)).evalf()",
    "cos(x-oo).evalf()",
    "sin(x+zoo).evalf()",
    "cos(exp(x-oo)).evalf()",
    "besselj(0,2**(x-oo)).evalf()",
    "cos(2**(x+oo)).evalf()",
    "atan(2**(x-oo)).evalf()",
    "cos(x*2**(-oo)).evalf()",
    "cos(y**(x-oo)).evalf()",
    "cos(2**(x-oo)+1).evalf()",
    "cos(2**(I*x-oo)).evalf()",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
