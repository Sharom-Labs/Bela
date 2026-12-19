"""Relational._eval_simplify scales linear coefficients by gcd_list, which
takes the gcd of all the polynomials in their common domain: a Float makes
it RR, so the scale is 1.0."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "simplify(Eq(Symbol('o',odd=True)-Symbol('n',negative=True),x*Float('3.14159',60)*E))",
    "simplify(Eq(Symbol('o',odd=True)-Symbol('n',negative=True),x*Float(2.5)*E))",
    "simplify(Eq(Symbol('o',odd=True)-Symbol('n',negative=True),x*pi))",
    "simplify(Ge(y-Symbol('n',negative=True),x*Float(2.5)*E))",
    "simplify(Eq(2*y-4*Symbol('n',negative=True),x*Float(2.5)*E))",
    "simplify(Eq(2*y-4*Symbol('n',negative=True),6*x*E))",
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
