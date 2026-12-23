"""heurisch pairs conjugate root factors with `collect(poly, I,
evaluate=False)` (exact=False): a factor with I inside a denominator is a
nontrivial `x + I*y` and stays a logarithm, not a log/atan pair."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "heurisch(1/(4*x**Rational(3,2)+49*sqrt(x)+4),x)",
    "heurisch(1/(x**3+x+1),x)",
    "integrate(1/(x**3+x+1),x)",
    "integrate(1/(x**3+2*x+1),x)",
    "ratint(1/(x**3+x+1),x,real=True)",
    "ratint(1/(x**2+2*x+3),x,real=True)",
    "ratint(x/(x**3+2*x+1),x,real=True)",
    "collect(x-sqrt(3)*I/6-49/(-2-2*sqrt(3)*I),I,evaluate=False)",
]


def run(M, src):
    import importlib

    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        heurisch=importlib.import_module(M.__name__ + ".integrals.heurisch").heurisch,
        ratint=importlib.import_module(M.__name__ + ".integrals.rationaltools").ratint,
    )
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    actual = run(sympy_bela, src)
    if src.startswith("integrate("):
        x = sympy_bela.Symbol("x")
        integrand = eval(src[len("integrate(") : -len(",x)")], {"x": x})
        assert_same_or_as_good(integrand, x, actual, expected)
    else:
        assert actual == expected
