"""``IndexedIntegral``: integration variables that are ``Indexed`` become
dummies named after them (a repeated one taking the dummy made last, as in
SymPy), the integral prints as an ``Integral`` and ``doit`` puts the
``Indexed`` objects back. SymPy's outcomes come from the reference-only
cache."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from reference_outcome import expected_outcome

CASES = [
    "str(IndexedIntegral(A[i], A[i]))",
    "str(IndexedIntegral(A[j], A[i]))",
    "str(IndexedIntegral(A[i]*A[j], (A[i], 0, 1)))",
    "str(IndexedIntegral(A[i]*A[j], (A[i], 0, 1)).doit())",
    "str(IndexedIntegral(A[i]*A[j], A[i], A[j]).doit())",
    "str(IndexedIntegral(A[i]*x, A[i], x).doit())",
    "str(IndexedIntegral(exp(A[i]), (A[i], 0, A[j])).doit())",
    "str(IndexedIntegral(A[i], A[i], A[i]))",
    "str(IndexedIntegral(A[i]*A[j], A[i], A[j], A[i]))",
    "str(IndexedIntegral(A[i], [A[i], 0, 2]).doit())",
    "isinstance(IndexedIntegral(A[i], A[i]), Integral)",
    "type(IndexedIntegral(A[i], A[i])).__name__",
]


def run(M, src):
    ns = {
        name: getattr(M, name) for name in ("IndexedBase", "Integral", "Symbol", "exp")
    }
    sandbox = import_module(M.__name__ + ".sandbox.indexed_integrals")
    i, j = M.symbols("i j", integer=True)
    ns.update(
        IndexedIntegral=sandbox.IndexedIntegral,
        A=M.IndexedBase("A"),
        i=i,
        j=j,
        x=M.Symbol("x"),
    )
    try:
        return repr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
