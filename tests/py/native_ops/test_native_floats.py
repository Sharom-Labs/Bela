from sympy_bela import sympy as sp


def test_sympy_dialect_keeps_its_float_behaviour():
    X = sp.Symbol("x")
    assert str(X + 0.1) == "x + 0.1"
    assert str(X**0.5) == "x**0.5"
    assert str(sp.sympify("0.1*x")) == "0.1*x"
    assert str((X + 0.1).subs(X, 0.2)) == "0.300000000000000"
