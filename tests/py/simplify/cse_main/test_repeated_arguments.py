"""`cse` keeps the value of unevaluated sums and products with repeated
arguments."""

import pytest
from sympy_bela.sympy import Add, Integer, Mul, cse, lambdify, pi, symbols

a, b, x, y = symbols("a b x y")


def add(*args):
    return Add(*args, evaluate=False)


def mul(*args):
    return Mul(*args, evaluate=False)


# With the values at a = 2, b = 3, x = 5, y = 7.
@pytest.mark.parametrize(
    "exprs, values",
    [
        ([add(a, b, x), add(a, a, b)], [10, 7]),
        ([add(a, a, b), add(a, a, x), add(a, a, a)], [7, 9, 6]),
        ([add(add(a, b), a, b)], [10]),
        ([add(add(a, b, x), a, b), a + b + x + y], [15, 17]),
        ([mul(x, x), 2 * x * y], [25, 70]),
        ([mul(mul(a, b), a, b), mul(a, b, b)], [36, 18]),
    ],
)
def test_values_survive(exprs, values):
    replacements, reduced = cse(exprs)
    known = {a: Integer(2), b: Integer(3), x: Integer(5), y: Integer(7)}
    for symbol, value in replacements:
        known[symbol] = value.subs(known)
    assert [e.subs(known) for e in reduced] == values


def test_lambdify():
    e = add(add(y, 2, pi), add(2, pi, pi))
    f = lambdify(y, e, "math", cse=True)
    assert f(0) == pytest.approx(4 + 3 * 3.141592653589793, rel=1e-15)
