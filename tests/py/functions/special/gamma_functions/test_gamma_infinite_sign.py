"""Gamma positivity tests the parity of floor, not a finite floor integer."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "argument", ["-oo", "oo", "zoo", "nan", "I*oo", "-pi", "-2*pi", "-S.Half"]
)
def test_gamma_infinite_sign(argument):
    def run(module):
        value = module.gamma(eval(argument, public(module)))
        properties = tuple(
            getattr(value, "is_" + key)
            for key in [
                "real",
                "positive",
                "negative",
                "nonpositive",
                "nonnegative",
                "zero",
                "finite",
            ]
        )
        return (
            properties,
            module.srepr(module.Abs(value)),
            module.srepr(module.Abs(1 / value)),
        )

    assert run(sympy_bela) == run(sympy), argument


@pytest.mark.parametrize(
    "source",
    [
        "Abs(binomial(x,-oo))",
        "Abs(x/gamma(-oo))",
        "Abs(gamma(-oo)*x)",
        "Abs(1/gamma(-oo)**2)",
    ],
)
def test_gamma_infinite_abs_factors(source):
    def run(module):
        env = public(module)
        env["x"] = module.Symbol("x")
        return module.srepr(eval(source, env))

    assert run(sympy_bela) == run(sympy), source
