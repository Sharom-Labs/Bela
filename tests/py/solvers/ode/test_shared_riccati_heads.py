"""Real function-class values, not textual stand-ins, cross both adapters."""

import importlib

from sympy_bela.sympy import Function, Symbol, diff

riccati = importlib.import_module("sympy_bela.sympy.solvers.ode.riccati")


def test_matching_uses_the_actual_head():
    x = Symbol("x")
    f = Function("same", positive=True)
    g = Function("same", negative=True)
    assert f is not g
    expr = diff(f(x), x) + f(x) ** 2 - 1

    def call(head):
        return riccati.match_riccati(expr, head, x)

    assert call(f) == (True, [1, 0, -1])
    assert call(g) == (False, [])


def test_fresh_nested_constant_result():
    first = riccati.construct_c_case_3()
    first[0].append(2)
    assert riccati.construct_c_case_3() == [[1]]
