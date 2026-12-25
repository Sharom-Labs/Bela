"""An unknown fact is never read as a denied one (numeric cross-checks)."""

import pytest
from sympy_bela.sympy import (
    Abs,
    Eq,
    I,
    Interval,
    Max,
    Ne,
    Piecewise,
    Q,
    Rational,
    S,
    Symbol,
    ask,
    atan2,
    exp,
    im,
    nan,
    oo,
    pi,
    radsimp,
    re,
    sign,
    sin,
    solve,
    solveset,
    sqrt,
)

n = Symbol("n", integer=True)
x = Symbol("x")
r = Symbol("r", real=True)
POINTS = (
    Rational(-7, 2),
    4 * I,
    I,
    S.One,
    S(2),
    sqrt(2),
    1 - 2 * I,
    Rational(-3, 5) + I / 3,
)


@pytest.mark.parametrize("base", (S(-1), S(-3), Rational(-1, 2)))
@pytest.mark.parametrize("numerator", (1, 3))
def test_half_integer_multiple_of_an_integer_may_be_an_integer(base, numerator):
    power = base ** (numerator * n / 2)
    for k in range(-4, 5):
        value = power.subs(n, k)
        for fact in ("is_real", "is_imaginary", "is_zero", "is_positive"):
            claim = getattr(power, fact)
            assert claim is None or claim == getattr(value, fact)
        assert re(power).subs(n, k).equals(re(value))
        assert Eq(power, 1).subs(n, k) == Eq(value, 1)
    odd = Symbol("odd", odd=True)
    assert (base ** (odd / 2)).is_imaginary is True


def test_ask_half_integer_exponent():
    y = Symbol("y")
    assert ask(Q.imaginary(x ** (y / 2)), Q.negative(x) & Q.integer(y)) is None
    assert ask(Q.imaginary(x ** (y / 2)), Q.negative(x) & Q.odd(y)) is not False


@pytest.mark.parametrize("power", (2, -2, 4))
def test_even_power_of_sign(power):
    z = Symbol("z", imaginary=True)
    assert (sign(z) ** power).subs(z, 3 * I) == I**power
    assert (sign(exp(x)) ** power).subs(x, I * pi / 2) == I**power
    assert sign(Symbol("s", real=True, nonzero=True)) ** power == 1


@pytest.mark.parametrize("facts", ({"infinite": True}, {"finite": False}))
def test_signs_of_infinite_extended_reals(facts):
    w = Symbol("w", extended_real=True, **facts)
    assert (2 * w).is_extended_positive is None
    for value in (oo, -oo):
        assert (w > 0).subs(w, value) == (value > 0)
        assert Max(w, 0).subs(w, value) == Max(value, 0)
        assert Piecewise((1, w > 0), (2, True)).subs(w, value) == (
            1 if value is oo else 2
        )
    assert 1 ** Symbol("u", infinite=True) is nan


def test_atan2_on_the_cut():
    for value in (-2, 0, 3):
        assert atan2(r, -oo).subs(r, value) == atan2(value, -oo)
    assert atan2(Symbol("p", nonnegative=True), -oo) == pi
    assert atan2(Symbol("m", negative=True), -oo) == -pi


def test_measure_of_an_interval_that_may_be_empty():
    for value in (-1, 0, 2):
        assert Interval(0, r).measure.subs(r, value) == Interval(0, value).measure
    assert Interval(0, Symbol("z", real=True, nonzero=True)).is_empty is None


@pytest.mark.parametrize(
    "denominator",
    (
        sqrt(2) + Abs(x),
        sqrt(Abs(x)),
        1 + sqrt(Abs(x)),
        1 + sqrt(im(x)),
        1 + sqrt(re(x)),
        sqrt(2) + (x**3) ** Rational(1, 3),
        sqrt(2) + sign(x),
        sqrt(sign(x)),
        sqrt(x**2) + 1,
        1 + sqrt(x),
    ),
)
def test_radsimp_keeps_the_value(denominator):
    result = radsimp(1 / denominator)
    for point in POINTS:
        expected = (1 / denominator).subs(x, point).evalf()
        value = result.subs(x, point).evalf()
        if expected.is_finite:
            assert value.is_finite, (denominator, result, point)
            assert abs(value - expected) < 1e-10, (denominator, result, point)


@pytest.mark.parametrize("point", (I, S(0), S(-2), 1 + I))
def test_simplified_piecewise_holds_at_complex_points(point):
    piecewise = Piecewise((sin(x) / x, Ne(x, 0)), (1, True))
    assert piecewise.simplify().subs(x, point).equals(piecewise.subs(x, point))


def test_integer_exponent_equation_retains_periodic_solutions():
    equation = Eq((-1) ** (n / 2), 1)
    assert 0 in solve(equation, n)
    solutions = solveset(equation, n, domain=S.Integers)
    for k in range(-6, 7):
        assert (k in solutions) == (k % 4 == 0)


@pytest.mark.parametrize("abscissa, angle", [(-oo, pi), (oo, S.Zero)])
def test_atan2_at_infinity_does_not_assume_a_finite_ordinate(abscissa, angle):
    y = Symbol("y", extended_positive=True)
    value = atan2(y, abscissa)
    assert value.subs(y, 2) == angle
    assert value.subs(y, oo) is nan


def test_one_to_an_extended_real_exponent_does_not_assume_finiteness():
    y = Symbol("y", extended_real=True)
    value = 1**y
    assert value.subs(y, -3) == 1
    assert value.subs(y, oo) is nan
    assert value.subs(y, -oo) is nan
