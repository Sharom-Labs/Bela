"""Add.flatten returns nan for a sum of coefficients that is nan, but a
term's first coefficient of nan (`Mul(nan, x)` kept from `exp_polar(nan)*x`)
becomes the term `Mul(nan, x)`, which evaluates to nan among the others."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "Add(Mul(exp_polar(nan),x),z)",
    "Add(Mul(exp_polar(nan),x),Mul(exp_polar(nan),x))",
    "Add(Mul(exp_polar(nan),x),2)",
    "Add(Mul(exp_polar(nan),x),nan*z)",
    "Add(Mul(exp_polar(nan),x),x)",
    "Add(Mul(exp_polar(nan),x),z,y)",
    "exp_polar(arg(0))*x+Float('-2.5',60)*z",
    "radsimp(exp_polar(Integer(0)/0)+Symbol('p',positive=True)/x)",
    "Mul(exp_polar(nan),x)*y",
    "x+nan",
    "x+y*nan",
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
