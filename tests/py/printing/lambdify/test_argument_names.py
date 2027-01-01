"""Arguments named like a constant or function of the modules."""

import inspect
import math

import pytest
from sympy_bela.sympy import Abs, E, Function, Symbol, lambdify, pi, sin

x = Symbol("x")


@pytest.mark.parametrize("module", ["math", "numpy", "mpmath"])
@pytest.mark.parametrize("cse", [False, True])
@pytest.mark.parametrize(
    "name, body, value",
    [
        ("pi", lambda s: pi * x + s, 0.5 * math.pi + 2),
        ("pi", lambda s: pi * x, 0.5 * math.pi),
        ("e", lambda s: E * x + s, 0.5 * math.e + 2),
        ("sin", lambda s: sin(x) + s, math.sin(0.5) + 2),
        ("sin", lambda s: sin(s), math.sin(2)),
        ("abs", lambda s: Abs(x) + s, 2.5),
    ],
)
def test_argument_does_not_hide_a_name_of_the_module(module, cse, name, body, value):
    pytest.importorskip(module)
    symbol = Symbol(name)
    f = lambdify([symbol, x], body(symbol), module, cse=cse)
    assert float(f(2, 0.5)) == pytest.approx(value, rel=1e-14)
    g = lambdify([(symbol, x)], [body(symbol)], module, cse=cse)
    assert float(g((2, 0.5))[0]) == pytest.approx(value, rel=1e-14)


def test_argument_does_not_hide_a_function_of_the_caller():
    s = Symbol("g")
    f = lambdify([s, x], Function("g")(x) + s, [{"g": lambda v: v * 10}, "math"])
    assert f(2, 3) == 32


def test_argument_keeps_its_name_where_it_hides_nothing():
    f = lambdify([Symbol("pi"), x], Symbol("pi") * x, "math")
    assert list(inspect.signature(f).parameters) == ["pi", "x"]
    assert f(pi=3, x=2) == 6
