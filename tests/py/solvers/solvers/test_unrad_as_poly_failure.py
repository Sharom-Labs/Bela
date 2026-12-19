"""unrad's Expr.as_poly failure, versus errors and inversions before it."""

import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

SOURCES = [
    "0**x+B",
    "x**A",
    "x/(x+A)",
    "bessely(0,x)-B",
    "uppergamma(x,B)",
    "besselj(B,x)",
    "zeta(x,B)",
    "assoc_legendre(A,1,x)",
    "(atan(x)-B)*x",
    "gamma(A+x)",
    "atan2(x+B,0)",
    "binomial(B,x)",
    "Ci(A*x)",
    "rf(x,B)",
    "Mod(x,B)",
    "root(B,x)",
    "bessely(x/A,1)",
    "beta(0,A+x)",
    "elliptic_k(x/A)",
    # These invert before unrad; noncommutativity alone must not force an error.
    "x+A",
    "A*x",
    "x*A",
    "x-A",
    "x**2",
    "sin(x)",
    "exp(x)",
]


@pytest.mark.parametrize("source", SOURCES)
@pytest.mark.parametrize("domain", ["S.Complexes", "S.Reals"])
def test_solveset_as_poly_failure(source, domain):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            A=module.Symbol("A", commutative=False),
            B=module.Symbol("B", commutative=False),
        )
        try:
            result = module.solveset(eval(source, ns), ns["x"], eval(domain, ns))
            return "ok", re.sub(
                r"dummy_index=-?\d+", "dummy_index=N", module.srepr(result)
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (source, domain)


@pytest.mark.parametrize("source", SOURCES)
def test_direct_unrad_as_poly_failure(source):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            A=module.Symbol("A", commutative=False),
            B=module.Symbol("B", commutative=False),
        )
        try:
            if module is sympy:
                from sympy.solvers.solvers import unrad
            else:
                from sympy_bela.sympy.solvers.solvers import unrad
            result = unrad(eval(source, ns), ns["x"])
            return "ok", str(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), source
