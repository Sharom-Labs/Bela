import pytest
from sympy_bela.sympy import (
    Abs,
    Interval,
    Rational,
    cbrt,
    reduce_inequalities,
    solve,
    sqrt,
    symbols,
)

x = symbols("x")
r = symbols("r", real=True)


@pytest.mark.parametrize("u", [x, r])
def test_absolute_value_below_an_irrational_number(u):
    right = Interval.open(1 - sqrt(2), 1 + sqrt(2))
    assert solve(Abs(u - 1) < sqrt(2), u).as_set() == right
    assert reduce_inequalities(Abs(u - 1) < sqrt(2), u).as_set() == right
    assert reduce_inequalities(2 ** Rational(1, 3) * Abs(u) <= 2, u).as_set() == Interval(
        -(cbrt(2) ** 2), cbrt(2) ** 2
    )
