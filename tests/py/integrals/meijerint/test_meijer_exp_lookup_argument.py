"""The lookup table's `exp(polar_lift(-1)*t)` matches
`t = p*z**q/exp_polar(I*pi)`: exp(x**3) becomes a G function of
`x**3*exp_polar(-I*pi)`, which fixes the antiderivative's phase factor."""

import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from integral_answers import assert_same_or_as_good
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "integrate(exp(x**3),x)",
    "integrate(exp(2*x**3),x)",
    "integrate(exp(-x**3),x)",
    "integrate(exp(-2*x**3),x)",
    "integrate(exp(y*x**3),x)",
    "integrate(exp(-y*x**3),x)",
    "integrate(exp(I*x**3),x)",
    "integrate(x*exp(x**3),x)",
    "integrate(exp(x**3),(x,0,1))",
    "integrate(exp(-x**3),(x,0,oo))",
    "integrate(exp(x),(x,0,oo))",
    "integrate(AccumBounds(-1,1)*exp(x**3),x)",
    "integrate(-exp((2*x)**(-2/I)),x)",
    "meijerint._rewrite_single(exp(x**3),x)",
    "meijerint._rewrite_single(exp(x),x)",
    "meijerint._rewrite_single(exp(-pi*x),x)",
    "meijerint._rewrite_single(exp(Symbol('p',positive=True)*x),x)",
    "meijerint._rewrite1(exp(x**2),x)",
]


def namespace(M):
    import importlib

    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        meijerint=importlib.import_module(M.__name__ + ".integrals.meijerint"),
    )
    return ns


def run(M, src):
    try:
        return M.srepr(eval(src, namespace(M)))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    actual = run(sympy_bela, src)
    integral = None
    if re.fullmatch(r"integrate\(.*,x\)", src):
        ns = namespace(sympy_bela)
        integral = eval(src[len("integrate(") : -len(",x)")], ns), ns["x"]
    # docs/known-differences-index.md bug 9: SymPy's results are wrong for x < 0.
    expected = verified_sympy_bugs.replaced(
        ("test_meijer_exp_lookup_argument", src), expected, actual, integral
    )
    if integral is not None:
        assert_same_or_as_good(*integral, actual, expected)
    else:
        assert actual == expected
