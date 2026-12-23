"""Trig integrals across parameter domains and half-angle cuts.

Definite integrals cannot subtract F(b) - F(a) across unknown jumps, and
indefinite integrals should decline if no method finds a valid primitive.
"""

import itertools

import mpmath as mp
import pytest
import sympy_bela.sympy as s
from integral_answers import assert_same_or_as_good


def test_trig_quotient_with_gaussian_constant_has_no_internal_error():
    x = s.Symbol("x")
    f = 1 / (s.sin(x) + 2 * s.cos(x) + 2 + 4 * s.I / 3)
    primitive = s.integrate(f, x)
    assert_same_or_as_good(f, x, primitive, s.Integral(f, x))


A_VALUES = [s.Integer(2), s.Integer(3), s.Rational(5, 2)]
B_VALUES = [s.Integer(1), s.Rational(1, 2)]


def numeric(e):
    return complex(s.N(e, 30))


def reference(a, b, trig):
    with mp.workdps(30):
        fa, fb = mp.mpf(str(s.N(a, 30))), mp.mpf(str(s.N(b, 30)))
        return complex(
            mp.quad(lambda t: 1 / (fa + fb * trig(t)), [0, mp.pi, 2 * mp.pi])
        )


@pytest.mark.parametrize(("a", "b"), list(itertools.product(A_VALUES, B_VALUES)))
def test_numeric_parameters_match_closed_form(a, b):
    x = s.Symbol("x")
    closed = 2 * s.pi / s.sqrt(a**2 - b**2)
    for trig, mp_trig in [(s.cos, mp.cos), (s.sin, mp.sin)]:
        got = s.integrate(1 / (a + b * trig(x)), (x, 0, 2 * s.pi))
        assert abs(numeric(got) - numeric(closed)) < 1e-12
        assert abs(numeric(got) - reference(a, b, mp_trig)) < 1e-12


@pytest.mark.parametrize(("a", "b"), list(itertools.product(A_VALUES, B_VALUES)))
def test_symbolic_parameter_result_agrees_after_substitution(a, b):
    # Either a correct closed form or an unevaluated Integral, never 0.
    x, p, q = s.symbols("x p q")
    closed = numeric(2 * s.pi / s.sqrt(a**2 - b**2))
    general = s.integrate(1 / (p + q * s.cos(x)), (x, 0, 2 * s.pi))
    got = general.subs({p: a, q: b}).doit()
    assert abs(numeric(got) - closed) < 1e-12
    if b == 1:
        unit = s.integrate(1 / (p + s.cos(x)), (x, 0, 2 * s.pi))
        assert abs(numeric(unit.subs(p, a).doit()) - closed) < 1e-12


def test_tan_half_angle_pole_inside_interval_is_not_skipped():
    # The antiderivative tan(x/2) has a pole at pi, where the positive
    # integrand 1/(1 + cos(x)) is not integrable: never tan(pi) - tan(0) = 0.
    x = s.Symbol("x")
    assert s.integrate(1 / (1 + s.cos(x)), (x, 0, 2 * s.pi)) == s.oo


def test_tan_half_angle_without_pole_inside_is_unchanged():
    x = s.Symbol("x")
    got = s.integrate(1 / (1 - s.cos(x)), (x, 1, 3))
    assert (
        abs(
            numeric(got)
            - numeric(1 / s.tan(s.Rational(1, 2)) - 1 / s.tan(s.Rational(3, 2)))
        )
        < 1e-12
    )


def test_periodic_sign_survives_an_outer_variable():
    # The inner integral keeps the sign condition sin(x) >= 0 as it is: over
    # all reals it holds on a lattice of intervals, which the integral over x
    # could not read. Over a whole period |sin(x)|*x needs both signs.
    x, y = s.symbols("x y")
    f = s.sqrt(s.sin(x) ** 2)
    assert s.integrate(f * s.cos(x), (y, 0, 1), (x, 0, s.pi / 2)) == s.Rational(1, 2)
    assert s.integrate(s.Abs(s.sin(x)), (y, 0, 3), (x, -s.pi, 2 * s.pi)) == 18
