from sympy_bela import expand_many
from sympy_bela.sympy import expand, symbols

x, y = symbols("x y")


def test_expand_many():
    items = [x*(x + y), (x + 1)**2]
    assert expand_many(items) == [expand(e) for e in items]
