"""`refine` of a power whose base is a negative number written as a sum."""

import pytest
from sympy_bela.sympy import Q, Symbol, refine, sqrt, symbols

n, x = symbols("n x")
m = Symbol("m", integer=True)
b = 1 - sqrt(2)


@pytest.mark.parametrize("given", [1 / b, x / b, b**-3, b**3, b ** (2 * m + 1), 1 / (2 - sqrt(3))])
def test_an_odd_power(given):
    for assumptions in (True, Q.positive(x)):
        found = refine(given, assumptions)
        point = {x: 3, m: 2}
        assert found.subs(point).equals(given.subs(point))
        assert refine(found, assumptions) == found


def test_with_assumptions():
    assert refine(b**n, Q.even(n)).subs(n, 4).equals(b**4)
    assert refine(b**n, Q.odd(n)).subs(n, 3).equals(b**3)
    assert refine((-2) ** n, Q.even(n)) == 2**n
    assert refine((-2) ** n, Q.odd(n)) == -(2**n)
