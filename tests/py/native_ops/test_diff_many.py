from sympy_bela import diff_many
from sympy_bela.sympy import cos, diff, sin, symbols

x, y = symbols("x y")


def test_diff_many():
    items = [x**2*y, sin(x)]
    assert diff_many(items, x) == [diff(e, x) for e in items]
