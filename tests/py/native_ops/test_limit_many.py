from sympy_bela import limit_many
from sympy_bela.sympy import limit, symbols

x, y = symbols("x y")


def test_limit_many():
    items = [x + 1, x**2*y]
    assert limit_many(items, x, 0) == [limit(e, x, 0) for e in items]
