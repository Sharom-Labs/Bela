"""N of a hypergeometric function of a polar number, and of a sum with one."""

import pytest
from sympy_bela.sympy import I, N, Rational, Symbol, diff, exp_polar, gamma, hyper, log, pi, sqrt

x = Symbol("x")
TURN = exp_polar(2 * I * pi)
UPPER, LOWER = (Rational(-7, 4), Rational(1, 2)), (Rational(-3, 4),)


def close(a, b):
    return abs(complex(a) - complex(b)) <= 1e-12 * abs(complex(b))


@pytest.mark.parametrize("z", [Rational(1, 4), 4, -4, 3 + I, Rational(39, 4)])
def test_the_series_has_one_value_around_zero(z):
    assert close(N(hyper(UPPER, LOWER, z * TURN)), N(hyper(UPPER, LOWER, z)))
    assert close(N(hyper((1,), (2,), z * TURN)), N(hyper((1,), (2,), z)))


@pytest.mark.parametrize(
    "point",
    [Rational(1, 3), Rational(9, 10), Rational(11, 10), Rational(5, 2), Rational(-11, 10)],
)
def test_an_antiderivative_with_a_turn_has_values_past_the_unit_circle(point):
    answer = (
        gamma(Rational(-7, 4))
        * hyper(UPPER, LOWER, x**4 * TURN)
        / (4 * x**7 * gamma(Rational(-3, 4)))
    )
    f = 1 / (x**8 * sqrt(1 - x**4))
    assert N(answer.subs(x, point)).is_number
    assert close(N(diff(answer, x).subs(x, point)), N(f.subs(x, point)))


def test_a_term_of_a_sum_is_an_ordinary_number():
    assert close(N(1 + 3 * TURN), 4)
    assert close(N(1 + exp_polar(3 * I * pi)), 0) or N(1 + exp_polar(3 * I * pi)) == 0


def test_a_polar_number_by_itself_stays_one():
    # Its root and its logarithm depend on the turn.
    assert N(TURN) == TURN
    assert N(log(4 * TURN)).has(exp_polar)
    assert close(N(sqrt(TURN)), -1)
