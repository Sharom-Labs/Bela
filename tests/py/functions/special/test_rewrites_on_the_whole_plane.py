"""A rewrite has the value of the function on both sides of every cut."""

import pytest
from sympy_bela.sympy import (
    Chi,
    Ci,
    Ei,
    I,
    Rational,
    Shi,
    Si,
    besseli,
    besselj,
    besselk,
    bessely,
    exp,
    exp_polar,
    expint,
    pi,
    polar_lift,
    symbols,
    uppergamma,
)

z = symbols("z")
p = symbols("p", positive=True)
n = symbols("n")
third = Rational(1, 3)
POINTS = [
    Rational(3, 2) + I / 3,
    2,
    2 * I,
    -2 * I,
    -2,
    -1 + I,
    -1 - I,
    1 - I,
    -Rational(5, 2) + I / 9,
    -Rational(5, 2) - I / 9,
]


def agree(f, g):
    assert f != g
    for point in POINTS:
        assert abs((f - g).subs(z, point).n(20)) < 1e-12, point


@pytest.mark.parametrize("target", [expint, Ei, uppergamma])
@pytest.mark.parametrize("f", [Ei, Si, Ci, Shi, Chi, lambda z: expint(1, z), lambda z: expint(3, z)])
def test_exponential_integrals(f, target):
    given = f(z)
    found = given.rewrite(target)
    if found != given:
        agree(given, found)


@pytest.mark.parametrize("target", [besselj, bessely, besseli])
@pytest.mark.parametrize("order", [third, Rational(5, 2)])
@pytest.mark.parametrize("f", [besselj, bessely, besseli, besselk])
def test_bessel_functions(f, order, target):
    if f is not target:
        agree(f(order, z), f(order, z).rewrite(target))


def test_short_forms_where_they_hold():
    assert Ei(p).rewrite(expint) == -expint(1, p * polar_lift(-1)) - I * pi
    assert besseli(n, p).rewrite(besselj) == exp(-I * n * pi / 2) * besselj(n, polar_lift(I) * p)
    lifted = p * exp_polar(I * pi)
    assert Ei(lifted).rewrite(expint) == -expint(1, lifted * polar_lift(-1)) - I * pi


def test_back_again():
    assert Ei(z).rewrite(expint).rewrite(Ei) == Ei(z)
    assert expint(1, z).rewrite(Ei).rewrite(expint) == expint(1, z)
    assert besselj(n, I * p).rewrite(besseli) == (I * p) ** n * p ** (-n) * besseli(n, p)
