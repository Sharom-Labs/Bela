from sympy_bela import from_bytes, to_bytes
from sympy_bela.sympy import symbols


def test_from_bytes():
    x = symbols("x")
    assert from_bytes(to_bytes([x / 2, 3])) == [x / 2, 3]
