from sympy_bela import factor_many
from sympy_bela.sympy import factor, symbols

x, y = symbols("x y")


def test_factor_many():
    items = [x**2 + x*y, x**2 - 1]
    assert factor_many(items) == [factor(e) for e in items]
