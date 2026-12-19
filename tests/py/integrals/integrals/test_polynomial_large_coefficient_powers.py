"""integrate's `f.as_poly(x).integrate().as_expr()` shortcut only collects
terms, so coefficient powers past a machine word (Python ints in SymPy's
ZZ[y, E]) must not stop it, even several of one base."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "integrate((exp(2**64+1)+2*x*Symbol('r',real=True))**4,x)",
    "integrate((n/k+binomial(y,Rational(-1,2))+y**(2**64+1))*(Rational(2,3)*(y+x)),x)",
    "integrate((y**(2**64+1)+1)*(y+x),x)",
    "integrate(x*exp(2**64+1)+x**2*exp(2**65),x)",
    "integrate((x+exp(2**64+1))**2*(x+y**(2**63)),x)",
    "integrate(x*y**(2**64+1)/(y**(2**64)+1),x)",
    "integrate(x*(y**(2**64+1)+y),x)",
    "integrate(x**2*y**(2**64)*z**(2**64),x)",
    "cancel((2*x*y**(2**64+1)+2*y)/4,x)",
    "cancel((x*y**(2**64+1)*z+y*z)/(2*z),x)",
]


def run(M, src):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        z=M.Symbol("z"),
        n=M.Symbol("n", negative=True),
        k=M.Symbol("k", integer=True),
    )
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
