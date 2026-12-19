"""Integration shares hyperexpand's completion rule for Slater sums."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from module_namespace import public

PARAMETRIC = [
    "besselj(n,x)",
    "bessely(n,x)",
    "besseli(n,x)",
    "besselk(n,x)",
    "besselj(n,2*x)",
    "bessely(n,2*x)",
    "besseli(n,2*x)",
    "besselk(n,2*x)",
]
# n does not occur, so assumptions on n cannot change these.
ORDER_ZERO = ["besselj(0,x)", "bessely(0,x)", "besseli(0,x)", "besselk(0,x)"]


@pytest.mark.parametrize(
    "source,assumptions",
    [(s, a) for s in PARAMETRIC for a in ({}, {"real": True})]
    + [(s, {}) for s in ORDER_ZERO],
)
def test_meijer_residual_hyper(source, assumptions, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), n=module.Symbol("n", **assumptions))
        return module.srepr(module.integrate(eval(source, ns), ns["x"]))

    expected = sympy_reference.expected_value(
        (
            "test_meijer_residual_hyper",
            source,
            assumptions,
        ),
        lambda: run(sympy),
    )
    actual = run(sympy_bela)
    # Verified SymPy bugs bela fixes (docs/known-differences-index.md, bug 8).
    expected = verified_sympy_bugs.replaced(
        ("test_meijer_residual_hyper", source, repr(assumptions)), expected, actual
    )
    assert actual == expected, (source, assumptions)
