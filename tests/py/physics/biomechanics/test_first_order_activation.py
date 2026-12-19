"""FirstOrderActivationDeGroote2016: constants, defaults, the rate's
behaviour, equality and repr."""

import pytest
from sympy_bela.physics.biomechanics import FirstOrderActivationDeGroote2016
from sympy_bela.sympy import Float, Matrix, Rational, Symbol


def rate(act, e, a):
    return act.rhs()[0].subs({act.e: e, act.a: a})


def test_activation_first_order_init():
    act = FirstOrderActivationDeGroote2016("m", smoothing_rate=10)
    assert (act.tau_a, act.tau_d, act.b) == (Symbol("tau_a_m"), Symbol("tau_d_m"), 10)
    # Numeric constants are not free parameters.
    assert act.p == Matrix([Symbol("tau_a_m"), Symbol("tau_d_m")])
    with pytest.raises(AttributeError, match="immutable and already has value 10"):
        act.smoothing_rate = 5


def test_activation_first_order_with_defaults():
    act = FirstOrderActivationDeGroote2016.with_defaults("m")
    assert (act.tau_a, act.tau_d, act.b) == (
        Float("0.015"),
        Float("0.060"),
        Float("10.0"),
    )
    assert act.p.shape == (0, 1)


def test_activation_first_order_rhs():
    act = FirstOrderActivationDeGroote2016.with_defaults("m")
    # No change once activation equals excitation.
    for level in (Rational(0), Rational(1, 3), Float("0.9")):
        assert rate(act, level, level) == 0
    # Activation rises toward a higher excitation and falls toward a lower.
    a = Rational(1, 4)
    for gap in (Rational(1, 10), Rational(1, 2)):
        assert rate(act, a + gap, a).evalf() > 0
        assert rate(act, a - gap / 3, a).evalf() < 0
    assert act.M == Matrix([1])


def test_activation_first_order_eq():
    m = FirstOrderActivationDeGroote2016("m")
    assert m == FirstOrderActivationDeGroote2016("m")
    assert m != FirstOrderActivationDeGroote2016("n")
    assert m != FirstOrderActivationDeGroote2016.with_defaults("m")


def test_activation_first_order_repr():
    assert repr(FirstOrderActivationDeGroote2016("m")) == (
        "FirstOrderActivationDeGroote2016('m', activation_time_constant=tau_a_m, "
        "deactivation_time_constant=tau_d_m, smoothing_rate=b_m)"
    )
