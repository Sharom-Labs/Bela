from sympy_bela import to_bytes
from sympy_bela.sympy import symbols


def test_to_bytes():
    x = symbols("x")
    assert to_bytes(x / 2 + 1) == to_bytes(1 + x / 2) != to_bytes(x)
