"""The entire function behind Ei(x) - log(x) keeps its value for x < 0."""

import mpmath
import pytest

import sympy_bela.sympy as s

x = s.Symbol("x")
k = s.Symbol("k", integer=True)
POINTS = (s.Rational(3, 2), -s.Rational(3, 2), -4, 2 * s.I, 1 + s.I, -1 + s.I, -1 - s.I)


@pytest.mark.parametrize(
    "upper, lower",
    [((1, 1), (2, 2)), ((1, 1), (2, 3)), ((1, 2), (3, 3)), ((2, 2), (3, 3))],
)
@pytest.mark.parametrize("argument", [x, -x, 2 * x, -(x**2), x**2, x / 3])
def test_value_on_every_side(upper, lower, argument):
    closed = s.hyperexpand(s.hyper(upper, lower, argument))
    assert not closed.has(s.hyper)
    for v in POINTS:
        z = complex(argument.subs(x, v).n())
        want = complex(mpmath.hyp2f2(*upper, *lower, z))
        assert abs(complex(closed.subs(x, v).n()) - want) < 1e-10 * (1 + abs(want))


def test_real_form_for_a_positive_argument():
    p = s.Symbol("p", positive=True)
    closed = s.hyperexpand(s.hyper((1, 1), (2, 2), p))
    assert closed.has(s.Ei) and not closed.has(s.Chi)


@pytest.mark.parametrize(
    "term, first",
    [(x**k / (k * s.factorial(k)), 1), (x**k / (s.factorial(k) * (k + 1) ** 2), 0)],
)
def test_sum(term, first):
    closed = s.summation(term, (k, first, s.oo))
    for v in (s.Rational(3, 2), -s.Rational(3, 2)):
        want = sum(term.subs({x: v, k: i}).n() for i in range(first, 40))
        assert abs(closed.subs(x, v).n() - want) < 1e-12
