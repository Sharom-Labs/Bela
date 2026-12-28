"""``collect`` raises AttributeError for a noncommutative symbol, and the
series code (``as_coeff_exponent``, ``leadterm``, ``Order.contains``) lets it through rather than catching it as a
ValueError: against SymPy (outcomes from the reference-only cache; bela
runs live). ``Limit.doit`` returns the limit unevaluated instead."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "collect(1/n, n)",
    "(1/n).as_coeff_exponent(n)",
    "n.as_coeff_exponent(n)",
    "(1/n).leadterm(n)",
    "Limit(1/n, n, 0).doit(heuristics=False)",
    "Order(1, n).contains(n)",
    "Order(n).contains(n**2)",
    "transpose(Order(n*x))",
    "conjugate(Order(n*x))",
    "adjoint(Order(n*x))",
    "transpose(Order(n))",
    "transpose(Order(x))",
    "conjugate(Order(x**2*n))",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), n=M.Symbol("n", commutative=False))
    try:
        v = eval(src, ns)
        return M.srepr(v) if isinstance(v, M.Basic) else str(v)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    if src.startswith("Limit("):
        assert expected == "ERR AttributeError"
        expected = run(sympy_bela, "Limit(1/n, n, 0)")
    assert run(sympy_bela, src) == expected
