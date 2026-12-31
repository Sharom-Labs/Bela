from sympy_bela import simplify_many
from sympy_bela.sympy import cos, simplify, sin, symbols

x, y = symbols("x y")


def test_simplify_many():
    items = [sin(x)**2 + cos(x)**2, (x**2 - 1)/(x - 1)]
    assert simplify_many(items) == [simplify(e) for e in items]
