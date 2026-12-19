"""Nested powers use actual relational decisions, not binary64 cutoffs."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "((I*k)**Rational(3,2))**x",
        "(x**cot(2**64+1))**x",
        "(x**Ei(-1))**x",
        "sqrt(x**sin(fibonacci(pi)))",
        "(besselk(0,-1)**-1)**x",
        "(2**(r+I))**x",
        "(x**(1-Rational(1,10**15)))**x",
        "(x**(1+Rational(1,10**15)))**x",
        "(x**(2-Rational(1,10**15)))**x",
        "(x**(2+Rational(1,10**15)))**x",
        "((I*k)**Rational(5,2))**x",
        "sqrt(x**2)",
        "sqrt((-x)**2)",
        "(x**y)**2",
        "(x**I)**x",
        "(x**(1+I))**x",
        "(2**(r+3*I))**x",
        "(2**(r+10*I))**x",
        "sqrt(2**(r+10*I))",
        "sqrt((-2)**(r+I))",
        "((r+I)**Rational(3,2))**x",
    ],
)
def test_power_branch_comparisons(source):
    def run(module):
        env = public(module)
        env.update(zip("xy", module.symbols("x y")))
        env["k"] = module.Symbol("k", integer=True)
        env["r"] = module.Symbol("r", real=True)
        try:
            return "ok", module.srepr(eval(source, env))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), source
