"""Mul.flatten returns nan for a zero coefficient times an Add with an
infinite term, also a noncommutative Add: the coefficient is zero when it
is a Float zero too (not coeff)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "Float('-0.0',5)*(Symbol('A',commutative=False)+oo)",
    "Mul(Float('-0.0',5),Symbol('A',commutative=False)+oo)",
    "(Symbol('A',commutative=False)+oo)*Float('-0.0',5)",
    "Float('0.0')*(Symbol('A',commutative=False)-oo)",
    "Float('0.0')*(Symbol('A',commutative=False)+zoo)",
    "Float('0.0')*(Symbol('A',commutative=False)+1)",
    "Float('0.0')*Symbol('A',commutative=False)",
    "Integer(0)*(Symbol('A',commutative=False)+oo)",
    "Mul(Float('0.0'),x,Symbol('A',commutative=False)+oo)",
    "str(assoc_legendre(Float('-0.0',5)*(Symbol('A',commutative=False)+oo),1,x))",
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
