"""``Factors.normal`` compares a numeric exponent difference with
``exp > 0``, which raises TypeError for ``oo - oo`` (nan); ``fu``'s
``trig_split`` goes through it."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Factors(e*y**oo).normal(Factors(k*y**oo))",
    "Factors(y**oo).normal(Factors(y**2))",
    "Factors(y**3).normal(Factors(y**2))",
    "Factors(y**2).normal(Factors(y**3))",
    "fu(y**oo*cos(x) + y**oo*sin(x))",
    "fu(e*y**oo*cos(x) + k*y**oo*sin(x))",
    "trigsimp(e*y**oo*cos(x) + k*y**oo*sin(x))",
    "simplify(I + w + y**oo - 49/(e + k + x) - sqrt(E) - cos(x*y*Float('1e-20')))",
    "gcd_terms(y**oo*x + y**oo*z)",
]


@pytest.mark.parametrize("source", CASES)
def test_factors_normal(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns["Factors"] = importlib.import_module(
            module.__name__ + ".core.exprtools"
        ).Factors
        ns["fu"] = importlib.import_module(module.__name__ + ".simplify.fu").fu
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            z=module.Symbol("z"),
            w=module.Symbol("w", nonzero=True),
            e=module.Symbol("e", even=True),
            k=module.Symbol("k", integer=True),
        )
        try:
            v = eval(source, ns)
            return "ok", str(v)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = sympy_reference.expected_value(
        ("test_factors_normal", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == tuple(expected)
