"""Solvers must not move independent NC factors across a dependent factor."""

import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "(x+A)/tanh(B)",
        "tanh(B)**-1*(x+A)",
        "(x+A)*B",
        "B*(x+A)",
        "A*(x+B)*A",
        "(x+A)*B*A",
        "2*(x+A)*B",
        "-2*(x+A)*B",
        "(x+A)/B",
        "B**-1*(x+A)",
        "(x+1)*B",
        "B*(x+1)",
        "(x+1)/y",
        "y*(x+1)",
        "Integer(0)",
        "Integer(2)",
    ],
)
@pytest.mark.parametrize(
    "operation", ["solveset(f,x)", "solveset(f,x,S.Reals)", "solve(f,x)"]
)
def test_noncommutative_independent_prefix(source, operation):
    def run(module, y_value=None):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            A=module.Symbol("A", commutative=False),
            B=module.Symbol("B", commutative=False),
        )
        try:
            ns["f"] = eval(source, ns)
            result = eval(operation, ns)
            if y_value is not None:
                result = result.subs(ns["y"], y_value)
            return "ok", re.sub(
                r"dummy_index=-?\d+", "dummy_index=N", module.srepr(result)
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    if source == "y*(x+1)" and operation.startswith("solveset("):
        # The documented affine solveset adoption keeps the y=0 fiber.
        assert run(sympy) == ("ok", "FiniteSet(Integer(-1))")
        if operation.endswith("S.Reals)"):
            assert run(sympy_bela) == (
                "ok",
                (
                    "ConditionSet(Symbol('x'), Equality(Mul(Symbol('y'), "
                    "Add(Symbol('x'), Integer(1))), Integer(0)), Reals)"
                ),
            )
        else:
            assert run(sympy_bela, 0) == ("ok", "Complexes")
            assert run(sympy_bela, 2) == ("ok", "FiniteSet(Integer(-1))")
    elif source == "y*(x+1)":
        x, y = sympy_bela.symbols("x y")
        (root,) = sympy_bela.solve(y * (x + 1), x)
        assert root == sympy_bela.Piecewise((-1, sympy_bela.Ne(y, 0)))
        assert root.subs(y, 2) == -1 and root.subs(y, 0) is sympy_bela.nan
    else:
        assert run(sympy_bela) == run(sympy), (source, operation)
