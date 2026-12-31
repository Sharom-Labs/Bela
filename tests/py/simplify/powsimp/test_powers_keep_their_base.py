"""A power of a product with an exponential isn't one of the exponential alone."""

import itertools

import pytest
from sympy_bela.sympy import (
    N,
    Rational,
    exp,
    powdenest,
    powsimp,
    simplify,
    sqrt,
    symbols,
)

x, y = symbols("x y")
p, r = symbols("p r", positive=True)
AT = {x: Rational(13, 10), y: Rational(7, 10), p: Rational(9, 5), r: Rational(3, 5)}


@pytest.mark.parametrize(
    "power",
    [
        (x**2 * exp(sqrt(2))) ** y,
        ((x + 1) * exp(sqrt(3))) ** y,
        ((x + 1) * exp(sqrt(p))) ** r,
        (exp(sqrt(3)) / x) ** r,
    ],
)
@pytest.mark.parametrize("function", [powdenest, powsimp, simplify])
def test_the_other_factors_stay(function, power):
    assert abs(N((function(power) - power).subs(AT))) < 1e-12


def test_values_of_nested_powers():
    bases = [exp(sqrt(2)), exp(p), 2**p, p ** Rational(1, 3), exp(sqrt(p)) * p, exp(2 * p) * x**2]
    for base, inner in itertools.product(bases, [y, r, Rational(1, 2)]):
        for power in (base**inner, (base * (x + 1)) ** inner, (base**inner) ** r):
            for value in (powdenest(power), powdenest(power, force=True), powsimp(power)):
                assert abs(N((value - power).subs(AT))) < 1e-12, power
