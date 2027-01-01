"""A rewrite has the value of the function on both sides of every cut."""

import pytest
from sympy_bela.sympy import (
    Chi,
    Ci,
    Ei,
    I,
    Piecewise,
    Rational,
    Shi,
    Si,
    besseli,
    besselj,
    besselk,
    bessely,
    besselsimp,
    exp,
    exp_polar,
    expint,
    jn,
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
@pytest.mark.parametrize(
    "f", [Ei, Si, Ci, Shi, Chi, lambda z: expint(1, z), lambda z: expint(3, z)]
)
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


@pytest.mark.parametrize("order", [0, 3, third])
def test_modified_bessel_in_spherical_form(order):
    original = besseli(order, z)
    rewritten = original.rewrite("jn")
    assert rewritten.has(jn)
    agree(original, rewritten)
    assert rewritten.subs(z, 0) == original.subs(z, 0)


# From the series of E1 and of J at the point itself: the turn by pi or pi/2
# keeps the argument within (-pi, pi].
@pytest.mark.parametrize(
    "f, target, point, value",
    [
        (
            expint(1, z * exp_polar(I * pi)),
            Ei,
            1 - I,
            -1.76462598556385 - 0.753822802079271 * I,
        ),
        (
            besselj(third, z * polar_lift(I)),
            besseli,
            1 + I,
            0.414024921925766 + 0.940286347895262 * I,
        ),
    ],
)
def test_a_polar_factor_beside_a_plain_symbol(f, target, point, value):
    assert abs(f.rewrite(target).subs(z, point).n() - value) < 1e-12


@pytest.mark.parametrize("f, target", [(besselj, besseli), (besseli, besselj)])
def test_the_plain_form_of_bessel_functions(f, target):
    assert f(0, z).rewrite(target).subs(z, 0) == 1
    assert not f(2, z).rewrite(target).has(Piecewise)
    assert not f(n, z).rewrite(target).has(Piecewise)


def test_the_incomplete_gamma_function_of_order_zero():
    assert uppergamma(0, z) == expint(1, z)
    assert uppergamma(0, p) == -Ei(-p)


def test_short_forms_where_they_hold():
    assert Ei(p).rewrite(expint) == -expint(1, p * polar_lift(-1)) - I * pi
    assert besseli(n, p).rewrite(besselj) == exp(-I * n * pi / 2) * besselj(
        n, polar_lift(I) * p
    )
    lifted = p * exp_polar(I * pi)
    assert Ei(lifted).rewrite(expint) == -expint(1, lifted * polar_lift(-1)) - I * pi


def test_back_again():
    assert Ei(z).rewrite(expint).rewrite(Ei) == Ei(z)
    assert expint(1, z).rewrite(Ei).rewrite(expint) == expint(1, z)
    assert besselj(n, I * p).rewrite(besseli) == (I * p) ** n * p ** (-n) * besseli(
        n, p
    )


def test_a_polar_factor_gets_the_short_form():
    assert besselsimp(besseli(n, z * polar_lift(I))) == exp(I * pi * n / 2) * besselj(
        n, z
    )
    assert besselsimp(besseli(n, z * polar_lift(-I))) == exp(-I * pi * n / 2) * besselj(
        n, z
    )
