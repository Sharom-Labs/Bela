"""`exptrigsimp` takes no negative factor out of a root."""

import pytest
from sympy_bela.sympy import (
    E,
    Rational,
    cosh,
    exp,
    exptrigsimp,
    simplify,
    sin,
    sqrt,
    symbols,
)

x = symbols("x")
root = Rational(1, 3)


@pytest.mark.parametrize(
    "e",
    [exp(x) * (E - 1) ** root, sin(x) * (E - 1) ** root, exp(x) * (exp(x) - 1) ** root],
)
def test_the_value_stays(e):
    for f in (exptrigsimp, simplify):
        for point in (Rational(3, 2), -2):
            assert abs((f(e) - e).subs(x, point).n(20)) < 1e-15


def test_a_positive_factor_is_still_taken():
    assert exptrigsimp(sqrt(1 + exp(x)) * exp(-x / 4)) == sqrt(2) * sqrt(cosh(x / 2))
