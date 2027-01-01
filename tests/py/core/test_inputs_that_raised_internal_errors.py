"""Inputs for which an error of the implementation came out: a comparison that
can't be decided, a float where an integer was expected, and a symbol that is its
own negative."""

import pytest
from sympy_bela.sympy import (
    Abs,
    AccumBounds,
    Eq,
    FiniteSet,
    Float,
    I,
    Integer,
    Intersection,
    Interval,
    Matrix,
    Or,
    Piecewise,
    Rational,
    S,
    Sum,
    Symbol,
    cos,
    diag,
    exp_polar,
    expand,
    gamma,
    gammasimp,
    log,
    logcombine,
    nfloat,
    oo,
    sin,
    solve,
    solveset,
    sqrt,
    symbols,
    tan,
    zoo,
)

x, y = symbols("x y")
p = Symbol("p", positive=True)
i = Symbol("i", integer=True)


def test_the_value_of_a_polar_number_on_an_unknown_sheet():
    e = exp_polar(I * p)
    assert e.evalf() == e
    assert abs(e.subs(p, 2).evalf() - (cos(2) + I * sin(2)).evalf()) < 1e-14


def test_the_value_of_a_finite_sum_with_a_symbol():
    for f in (x**i, sin(x * i)):
        value = Sum(f, (i, 0, 2)).evalf()
        exact = sum(f.subs({i: k, x: Rational(1, 3)}) for k in range(3))
        assert abs(value.subs(x, Rational(1, 3)).doit().evalf() - exact.evalf()) < 1e-13


@pytest.mark.parametrize("f", [sin, cos, tan])
def test_waves_of_bounds_with_a_symbol(f):
    e = f(AccumBounds(-p, p))
    assert e == f(AccumBounds(-p, p), evaluate=False)
    assert e.subs(p, 1) == f(AccumBounds(-1, 1))


def test_integers_in_an_interval_with_a_symbolic_end():
    found = Intersection(S.Integers, Interval(x, 2))
    assert set(found.subs(x, 0)) == {0, 1, 2}
    found = Intersection(S.Naturals, Interval(p, 4))
    assert set(found.subs(p, Rational(5, 2))) == {3, 4}


@pytest.mark.parametrize("big", ["20000000001.5", "1e60"])
def test_eigenvalues_of_a_matrix_with_a_long_float(big):
    big = Float(big, 30)
    low, high = sorted(Matrix([[big, 0], [0, 1]]).eigenvals())
    assert abs(low - 1) < 1e-14 and abs(high / big - 1) < 1e-14


def test_eigenvalues_of_a_matrix_with_a_float_of_100_digits():
    found = Matrix([[Float("1.5", 100), 1], [2, 3]]).eigenvals()
    assert abs(sum(found) - 4.5) < 1e-13


def test_characteristic_polynomial_over_complex_floats():
    found = diag(Float(0.5), I).charpoly(x).as_expr()
    assert expand(found - (x - 0.5) * (x - I)) == 0


def test_a_root_of_minus_infinity_times_a_symbol():
    assert sqrt(-oo * Abs(x)).subs(x, 2) == oo * I


def test_gammasimp_with_a_float():
    f = gamma(x + S.Half) * gamma(x + 0.25)
    at = {x: Rational(1, 3)}
    assert abs(gammasimp(f).subs(at).evalf() - f.subs(at).evalf()) < 1e-12


def test_infinity_times_a_logarithm():
    assert logcombine(log(p) * zoo) == log(p) * zoo


def test_floats_in_a_compound_condition():
    f = Piecewise((x / 3, Or(x < Rational(1, 2), y < 2)), (1, True))
    assert nfloat(f).args[0][1] == Or(x < 0.5, y < 2.0)


def test_solve_a_piecewise_that_is_one_expression():
    assert solve(Piecewise((0, Eq(y, 0)), (x * y, True)), x) == [Integer(0)]
    assert solve(Piecewise((0, Eq(x, 0)), (x, True)), x) == [Integer(0)]


@pytest.mark.parametrize(
    "base,value,found",
    [
        (-2, Rational(1, 4), {-2}),
        (-2, Rational(1, 8), set()),
        (-2, Rational(2, 3), set()),
        (Rational(-1, 2), -8, {-3}),
        (-3, -27, {3}),
    ],
)
def test_real_exponents_of_a_negative_base(base, value, found):
    assert solveset(S(base) ** x - value, x, S.Reals) == FiniteSet(*found)
