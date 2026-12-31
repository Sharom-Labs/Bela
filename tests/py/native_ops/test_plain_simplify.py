from sympy_bela._sympy_bela.simplify import _plain_simplify
from sympy_bela.sympy import simplify, symbols


def test_plain_simplify():
    x = symbols("x")
    square = x**2 + 2 * x + 1
    assert _plain_simplify(square + x - x) == square
    assert simplify(square) == (x + 1) ** 2
