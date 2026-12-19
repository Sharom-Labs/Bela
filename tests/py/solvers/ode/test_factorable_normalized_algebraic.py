"""Factorable's direct algebraic fallback must consume its solved equation."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("reducible", [False, True])
def test_normalized_algebraic_fallback_retains_upstream_constant_form(reducible):
    def run(module):
        x = module.Symbol("x")
        f = module.Function("f")(x)
        if reducible:
            equation = (
                module.diff(f, x) + 2 * module.diff(f, x, 3) + module.diff(f, x, 5)
            )
            solution = module.dsolve(equation, f, hint="nth_order_reducible")
        else:
            a, b, c, d = module.symbols("C1 C2 C3 C4")
            equation = (
                module.diff(f, x)
                - (a + b * x) * module.sin(x)
                - (c + d * x) * module.cos(x)
            )
            solution = module.dsolve(equation, f)
        assert module.checkodesol(equation, solution, func=f) == (True, 0)
        return module.srepr(solution)

    assert run(sympy_bela) == run(sympy)
