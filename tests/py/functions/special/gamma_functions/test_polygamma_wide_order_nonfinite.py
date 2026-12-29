"""mpc_psi settles a non-finite argument (special values, or to_int(-oo)'s
ValueError) before it uses the order: also for an order beyond a machine
word."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "polygamma(Integer(18446744073709551617),-oo).evalf()",
    "polygamma(Integer(18446744073709551617),-oo).is_positive",
    "to_cnf(Ge(0,polygamma(Integer(18446744073709551617),-oo)))",
    "Ge(0,polygamma(Integer(18446744073709551617),-oo))",
    "polygamma(3,-oo).evalf()",
    "polygamma(Integer(100),-oo).evalf()",
    "polygamma(Integer(18446744073709551617),oo).evalf()",
    "polygamma(Integer(18446744073709551617),nan).evalf()",
    "polygamma(Integer(18446744073709551617),-oo+I).evalf()",
    "polygamma(Integer(18446744073709551617),I*oo).evalf()",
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
    if src == "polygamma(Integer(18446744073709551617),-oo).is_positive":
        expected = "None"  # A direction to infinity supplies no sign.
    elif "-oo)" in src or "-oo+I" in src:
        # No number there. SymPy raises instead.
        relation = (
            "GreaterThan(Integer(0), polygamma(Integer(18446744073709551617), -oo))"
        )
        expected = "nan" if "evalf" in src else relation
    else:
        expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
