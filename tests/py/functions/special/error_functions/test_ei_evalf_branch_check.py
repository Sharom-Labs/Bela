"""Ei._eval_evalf first asks (z/polar_lift(-1)).is_positive, dividing by
Python's operator: an AccumBounds argument raises ValueError there."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "AccumBounds(-1,1)/polar_lift(-1)",
    "Ei(AccumBounds(-1,1)).evalf(30)",
    "AccumBounds(-1,1)/I",
    "AccumBounds(-1,1)/(1+I)",
    "AccumBounds(-1,1)/polar_lift(2)",
    "AccumBounds(-1,1)/x",
    "Ei(cos(-oo)).evalf(30)",
    "Ei(-2).evalf()",
    "Ei(2).evalf()",
    "Ei(polar_lift(-1)*2).evalf()",
    "Ei(x).evalf()",
    "Ei(-1+I).evalf()",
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
