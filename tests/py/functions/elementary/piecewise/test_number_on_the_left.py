"""Conditions with a plain number on the left side."""

import pytest

from sympy_bela.sympy import Eq, Integral, Ne, Piecewise, Rational, Sum, exp, exp_polar, I, log, oo, pi, symbols

x, k = symbols("x k")


@pytest.mark.timeout(20)
@pytest.mark.parametrize(
    "condition",
    [
        Eq(1, Integral(exp(-x), (x, 0, oo))),
        Eq(1, Sum(2**-k, (k, 1, oo))),
        Eq(0, log(6) - log(2) - log(3)),
        Ne(1, exp_polar(2 * I * pi)),
        Eq(Rational(1, 2), Integral(x, (x, 0, 1))),
        Eq(1.5, Integral(x, (x, 0, 1))),
    ],
    ids=str,
)
def test_the_piecewise_is_built(condition):
    value = Piecewise((1, condition), (2, True))
    assert value in (1, 2) or value.args[0].args[0] == 1
    assert Piecewise((x, condition & (x > 0)), (2, True)).subs(x, -1) == 2


@pytest.mark.timeout(20)
def test_a_value_makes_the_left_side_a_number():
    form = Piecewise((x, Ne(x, exp_polar(-2 * I * pi))), (2, True))
    assert form.subs(x, Rational(1, 2)) is not None
