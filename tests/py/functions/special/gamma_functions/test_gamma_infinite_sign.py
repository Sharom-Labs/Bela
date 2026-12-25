"""Gamma has a sign at finite real nonpoles, but not at negative infinity."""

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

    if argument in ("-oo", "zoo", "I*oo"):
        # Negative half-integers alternate in sign, and there are poles at
        # every nonpositive integer. No fact follows from a direction alone.
        value = sympy_bela.gamma(eval(argument, public(sympy_bela)))
        properties, _, _ = run(sympy_bela)
        assert properties == (None,) * 7
        for expression in (value, 1 / value):
            modulus = sympy_bela.Abs(expression)
            assert modulus.has(sympy_bela.gamma)
            assert modulus.is_zero is None
            assert modulus.is_finite is None
    else:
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
    env = public(sympy_bela)
    env["x"] = sympy_bela.Symbol("x")
    value = eval(source.removeprefix("Abs(").removesuffix(")"), env)
    assert eval(source, env) == sympy_bela.Abs(value, evaluate=False)
