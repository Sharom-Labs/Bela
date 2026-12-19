"""Hyperbolic imaginary transformations use reflected bounds operators."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from verified_sympy_bugs import corrected


@pytest.mark.parametrize("function", ["sinh", "cosh", "tanh", "coth", "sech", "csch"])
@pytest.mark.parametrize(
    "source",
    [
        "I*oo",
        "-I*oo",
        "sqrt(-oo)",
        "(-oo)**Rational(3,2)",
        "asin(Abs(-oo))",
        "I*AccumBounds(-1,1)",
        "-I*AccumBounds(-1,1)",
        "I*AccumBounds(1,2)",
        "-I*AccumBounds(1,2)",
        "I*AccumBounds(-oo,oo)",
        "-I*AccumBounds(-oo,oo)",
        "oo",
        "-oo",
        "zoo",
        "nan",
        "I",
        "-I",
        "I*pi/2",
        "-I*pi/2",
        "x",
    ],
)
def test_hyperbolic_bounds_dispatch(function, source):
    def run(module):
        env = public(module)
        env["x"] = module.Symbol("x")
        try:
            value = eval(source, env)
            return "ok", module.srepr(getattr(module, function)(value))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == corrected(
        ("bounds.scalar-hyperbolic", function, source), run(sympy)
    ), (function, source)
