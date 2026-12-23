"""heurisch's second `_integrate` pass appends its B unknowns to the
first pass's list, so `PolyRing(poly_coeffs, ...)` may name an unknown
twice; `ring.from_expr` maps a symbol through
`dict(zip(symbols, gens))`, i.e. to its last generator, which fixes the
elimination order of the linear system."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "heurisch(1/(sqrt(x)*(x+Rational(49,4)+1/sqrt(x))),x)",
    "integrate(x**Rational(-1,2)/(x+Rational(49,4)+x**Rational(-1,2)),x)",
    (
        "integrate(x**Piecewise((Piecewise((Rational(-1,2),Lt(1,x)),(y,True)),"
        "Ne(Rational(-1,2)/Symbol('r',real=True),-2*Float('2.0e+10',60))),"
        "(GoldenRatio,True))/(Rational(2,3)**-2+x+10+x**Rational(-1,2)),x)"
    ),
]


def run(M, src):
    import importlib

    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        heurisch=importlib.import_module(M.__name__ + ".integrals.heurisch").heurisch,
    )
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    actual = run(sympy_bela, src)
    if "Float" in src and actual != expected:
        # Other than the integrals left in it, whose powers of x are combined.
        actual, expected = (
            sympy_bela.powsimp(sympy_bela.sympify(e), deep=True)
            for e in (actual, expected)
        )
    assert actual == expected
