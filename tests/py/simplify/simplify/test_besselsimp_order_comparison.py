"""Bessel recurrence sorting failures stop simplification, not the caller."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


# Real infinite orders of J/Y loop in the reference's recurrence itself;
# use the terminating nonfinite neighbors here (I/K have no such recurrence).
@pytest.mark.parametrize(
    "function,order",
    [
        (function, order)
        for function in ["besselj", "bessely", "besseli", "besselk"]
        for order in ["zoo", "I*oo", "oo", "-oo"]
        if function in ["besseli", "besselk"] or order in ["zoo", "I*oo"]
    ],
)
@pytest.mark.parametrize("operation", ["besselsimp(e)", "simplify(e)"])
def test_bessel_order_comparison(function, order, operation):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        ns["e"] = eval(f"{function}(x,0)+{function}({order},64)", ns)
        # In any order: a term without a value comes last in bela.
        return sorted(map(module.srepr, eval(operation, ns).args))

    assert run(sympy_bela) == run(sympy), (function, order, operation)


def test_bessel_order_failure_retains_other_family_reductions():
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        ns["z"] = module.Symbol("z")
        e = eval(
            "besselj(0,z)+besselj(1,z)+besselj(2,z)+bessely(x,0)+bessely(zoo,64)", ns
        )
        return module.srepr(module.besselsimp(e))

    assert run(sympy_bela) == run(sympy)
