"""Fuzz 2026-11-14: a unit denominator needs no EX-field cancellation."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("full", [False, True])
@pytest.mark.parametrize(
    "source",
    [
        "x + oo",
        "x + zoo",
        "x - oo",
        "zoo*x",
        "oo*x",
        "-oo*x",
        "x**2 + oo*x + 1",
        "x**2 + zoo*x + 1",
        "(x + 1)**2",
        "2*(x + 1)**2",
        "x + y",
        "x*y + oo",
        "x + nan",
        "y*(x + 1)",
        "y*(x + 1)**2",
        "pi*(x + 1)",
        "(x + 1)/y",
    ],
)
def test_apart_unit_denominator_matches_live_reference(source, full):
    def run(module):
        x, y = module.symbols("x y")
        expression = eval(source, {**vars(module), "x": x, "y": y})
        return module.srepr(module.apart(expression, x, full=full))

    assert run(sympy_bela) == run(sympy)
