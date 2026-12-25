"""Values of the Appell function F1, against quadrature of its integral
(mpmath with 20 more digits), and where it has none."""

import pytest
from sympy_bela.sympy import I, N, Rational, S, appellf1, elliptic_pi, hyper, oo

THIRD, HALF = Rational(1, 3), S.Half
FIRST = "0.81712324133450581987828096740383100248370848330412631606641"
# At x = 99/100 and y = 49/50.
NEAR = "2.2691345877642243937189"


def close(value, reference, digits):
    reference = S(reference) if not isinstance(reference, str) else S(reference).n(80)
    return abs(value.n(80) - reference) <= abs(reference) * S(10) ** (1 - digits)


@pytest.mark.parametrize("digits", [15, 20, 30, 50])
def test_both_arguments_negative(digits):
    value = appellf1(THIRD, HALF, HALF, 4 * THIRD, -2, -HALF).evalf(digits)
    assert close(value, FIRST, digits)


def test_arguments_close_to_1():
    f = appellf1(THIRD, HALF, HALF, 4 * THIRD, Rational(99, 100), Rational(49, 50))
    assert close(f.evalf(15), NEAR, 15)
    assert close(f.evalf(20), NEAR, 20)
    # More digits only refine the value.
    assert close(f.evalf(30), f.evalf(50), 30)


def test_large_parameters():
    # The double series lost all digits here.
    value = appellf1(40, 30, 20, 50, -3, Rational(9, 10)).evalf()
    assert close(value, "0.000362541732355022168107894665902227642463", 15)


def test_equal_arguments_give_the_gauss_function():
    for x in [Rational(-19, 7), Rational(2, 5), Rational(999, 1000), 2 + I]:
        f = appellf1(HALF, THIRD, HALF, Rational(5, 2), x, x)
        g = hyper([HALF, THIRD + HALF], [Rational(5, 2)], x)
        assert abs(f.evalf(30) - g.evalf(30)) < 1e-28


def test_at_1_the_value_is_the_limit():
    f = appellf1(THIRD, HALF, HALF, 4 * THIRD, 1, HALF)
    near = appellf1(THIRD, HALF, HALF, 4 * THIRD, 1 - Rational(1, 10**40), HALF)
    assert abs(f.evalf(30) - near.evalf(30)) < 1e-18
    assert f.evalf(30).is_Float


def test_no_exception_without_a_value():
    # Infinite at 1, and undefined for this c.
    for arguments in [
        (THIRD, 3 * HALF, HALF, 4 * THIRD, 1, HALF),
        (THIRD, HALF, HALF, -2, HALF, THIRD),
    ]:
        f = appellf1(*arguments)
        assert f.evalf() == f and N(f, 30) == f
    assert appellf1(THIRD, HALF, HALF, 4 * THIRD, 1, 1).evalf() == oo


def test_elliptic_pi_on_the_other_branches():
    # The value from before the branch was found with machine numbers.
    value = elliptic_pi(Rational(5, 2), Rational(4, 5), Rational(12, 5)).evalf()
    assert abs(value - (S("-0.36184050744203357") - S("1.648144790035957") * I)) < 1e-14


@pytest.mark.parametrize("one", [1, 1.0])
def test_real_value_on_the_cuts(one):
    # a, b1, b2, and c are whole numbers, so the arguments' poles give only
    # residues, and these cancel, as t**2*f(t) goes to 0 far away.
    value = N(appellf1(2 * one, 1, 6, 4, 5, 6))
    assert value.is_real
    assert abs(value - 0.0063339426292673) < 1e-15
