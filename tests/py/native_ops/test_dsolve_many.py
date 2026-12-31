from sympy_bela import dsolve_many
from sympy_bela.sympy import Function, dsolve, exp, symbols

x, y = symbols("x y")
f = Function("f")(x)


def test_dsolve_many():
    items = [f.diff(x) - f, f.diff(x)]
    assert dsolve_many(items, f) == [dsolve(e, f) for e in items]
