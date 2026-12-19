"""Add, Mul and Pow of non-Expr arguments (a Basic, a Poly, a FiniteSet)
warn as SymPy's do and build what SymPy's build."""

import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "Add(Basic(), 1).args",
    "Mul(Poly(x, x), 1)",
    "Add(FiniteSet(x), 1).args",
    "Pow(Basic(), S.One)",
    "Pow(FiniteSet(x), S.One)",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"))
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        try:
            out = M.srepr(eval(src, ns))
        except Exception as e:  # noqa: BLE001 - compare the error
            return f"ERR {type(e).__name__}: {e}"
    warned = [
        (type(w.message).__name__, str(w.message))
        for w in caught
        if "Deprecation" in type(w.message).__name__
    ]
    return repr((out, warned))


@pytest.mark.parametrize("src", CASES)
def test_non_expr_arguments_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
