"""The dynamicsymbols factory shares live mutable time metadata with callers."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "d('q')",
    "d('q1 q2')",
    "d('q:3')",
    "d('q1,q2', 2)",
    "d('q', -1)",
    "d('q', M.Integer(2))",
    "d('q', 1.0)",
    "d([], 1.0)",
    "d(('x','y'), 1)",
    "d('q', real=True)",
    "d('q', positive=True)",
    "d('q', integer=True)",
    "d('q1,q2', commutative=False)",
    "d('q', cls=M.Symbol)",
]


def run(M, expression, changed_time):
    d = importlib.import_module(M.__name__ + ".physics.vector").dynamicsymbols
    old = d._t
    if changed_time:
        d._t = M.Symbol("tau", real=True)
    try:
        try:
            value = eval(expression, {"d": d, "M": M})
        except (TypeError, ValueError) as error:
            return type(error).__name__, str(error).replace("sympy_bela.", "sympy.")
        if not isinstance(value, list):
            value = [value]
        return [
            (M.srepr(x), str(x), x.is_real, x.is_commutative, x.is_integer)
            for x in value
        ]
    finally:
        d._t = old


@pytest.mark.parametrize("expression", CASES)
@pytest.mark.parametrize("changed_time", [False, True])
def test_factory(expression, changed_time):
    assert run(sympy_bela, expression, changed_time) == run(sympy, expression, changed_time)
