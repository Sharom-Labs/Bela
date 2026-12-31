from sympy_bela import series_many
from sympy_bela.sympy import series, symbols

x, y = symbols("x y")


def test_series_many():
    items = [x**2 + 1, x*y]
    assert series_many(items, x, 0, 5) == [series(e, x, 0, 5) for e in items]
