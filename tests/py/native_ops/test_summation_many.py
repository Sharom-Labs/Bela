from sympy_bela import summation_many
from sympy_bela.sympy import summation, symbols

x, y = symbols("x y")


def test_summation_many():
    items = [x, y]
    assert summation_many(items, (x, 1, 3)) == [summation(e, (x, 1, 3)) for e in items]
