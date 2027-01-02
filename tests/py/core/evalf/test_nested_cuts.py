"""Functions inside of others, on a cut that only an exact zero test shows."""

import pytest
from sympy_bela.sympy import (
    I,
    LambertW,
    N,
    Rational,
    acos,
    acosh,
    acoth,
    asin,
    atanh,
    besselj,
    cos,
    elliptic_e,
    elliptic_f,
    elliptic_k,
    elliptic_pi,
    erf,
    exp,
    exp_polar,
    im,
    log,
    lowergamma,
    pi,
    polylog,
    re,
    sin,
    sqrt,
)

THIRD = Rational(1, 3)
# Exactly -8 and -4, but written with imaginary parts.
CUBE = (1 - sqrt(3) * I) ** 3
FOURTH = (1 + I) ** 4
SMALL = exp(-Rational(9, 10))
U = CUBE * SMALL
# Not proved to be zero, and no digit tells.
ZERO = sin(1) ** 2 + cos(1) ** 2 - 1

ON_A_CUT = {
    "below -1": (U, -8 * SMALL),
    "above 1": (-U, 8 * SMALL),
    "beside -1": (FOURTH * SMALL, -4 * SMALL),
    "sum": (CUBE - pi, -8 - pi),
    "between -1 and 0": (CUBE * exp(-3), -8 * exp(-3)),
    "between 0 and 1": (-CUBE * exp(-3), 8 * exp(-3)),
}
INNER = {
    "asin": asin,
    "acos": acos,
    "atanh": atanh,
    "acosh": acosh,
    "acoth": acoth,
    "log": log,
    "cube root": lambda x: x**THIRD,
    "LambertW": LambertW,
}
OUTER = {
    "elliptic_f": lambda x: elliptic_f(x, THIRD),
    "elliptic_e": lambda x: elliptic_e(x, THIRD),
    "elliptic_pi": lambda x: elliptic_pi(Rational(5, 2), x, THIRD),
    "elliptic_k": elliptic_k,
    "polylog": lambda x: polylog(2, x),
    "lowergamma": lambda x: lowergamma(THIRD, x),
    "besselj": lambda x: besselj(THIRD, x),
    "asin": asin,
    "three levels": lambda x: elliptic_k(asin(x + 1)),
}


@pytest.mark.parametrize("digits", [15, 30])
@pytest.mark.parametrize(
    ("e", "value"),
    [
        # From mpmath, at -8*exp(-9/10).
        (elliptic_f(asin(U), THIRD), -0.571236211379388 + 2.02895910274881j),
        (
            elliptic_pi(Rational(5, 2), asin(U), THIRD),
            0.00779663662717331 + 0.661472923548116j,
        ),
        (elliptic_e(asin(U), THIRD), -2.06467075382444 + 0.76777315300621j),
        (asin(asin(U)), -0.663600625449201 + 1.58843835490502j),
        (polylog(2, asin(U)), -1.39348905825007 + 1.04404302092805j),
        (elliptic_f(acosh(U), THIRD), 3.32353962382627 + 1.98763314544727j),
    ],
)
def test_a_function_has_the_value_of_the_cut_inside_of_another(e, value, digits):
    assert abs(complex(N(e, digits)) - value) < 1e-13
    assert abs(complex(e) - value) < 1e-13


@pytest.mark.parametrize("outer", OUTER)
@pytest.mark.parametrize("inner", INNER)
def test_the_way_a_real_number_is_written_does_not_count(inner, outer):
    for hidden, plain in ON_A_CUT.values():
        value, expected = (OUTER[outer](INNER[inner](x)) for x in (hidden, plain))
        for digits in (15, 30):
            reference = complex(N(expected, digits))
            assert abs(complex(N(value, digits)) - reference) < 1e-12 * (
                1 + abs(reference)
            )


@pytest.mark.parametrize("sign", [1, -1])
@pytest.mark.parametrize("inner", [name for name in INNER if name != "LambertW"])
def test_no_digit_is_claimed_on_an_undecided_side(inner, sign):
    x = 2 * sign + I * ZERO
    if inner == "acoth" or sign == 1 and inner in ("acosh", "log", "cube root"):
        # Not on a cut: the value is the same from both sides.
        assert abs(complex(INNER[inner](x)) - complex(INNER[inner](2 * sign))) < 1e-13
        return
    for name in (
        "elliptic_f",
        "elliptic_k",
        "polylog",
        "lowergamma",
        "besselj",
        "three levels",
    ):
        value = OUTER[name](INNER[inner](x))
        with pytest.raises(TypeError):
            complex(value)


def test_a_part_beside_an_undecided_side_ends():
    # No precision tells the side of the cut.
    assert abs(float(re(atanh(-2 + I * ZERO))) + 0.549306144334055) < 1e-14
    part = im(atanh(-2 + I * ZERO), evaluate=False)
    with pytest.raises(TypeError):
        float(part)
    # That no value was found doesn't prove a zero: it is pi/2 or -pi/2.
    assert part.is_zero is None
    assert part.is_positive is None
    assert (ZERO + 1 / sin(ZERO)).is_positive is None
    # An exact zero is a value.
    assert re(exp_polar(-I * pi / 2), evaluate=False).is_zero is True


def test_a_part_that_both_sides_share_keeps_its_digits():
    x = -2 + I * ZERO
    for value, real in [
        (erf(asin(x)), complex(erf(asin(-2))).real),
        (x**THIRD, complex(N((-2) ** THIRD)).real),
    ]:
        part = N(value).as_real_imag()[0]
        assert abs(float(part) - real) < 1e-13
        with pytest.raises(TypeError):
            complex(value)


def test_beside_the_cut_the_side_counts():
    for sign in (1, -1):
        beside = elliptic_f(asin(-3 + sign * I * exp(-300)), THIRD)
        value = complex(elliptic_f(asin(-3), THIRD))
        assert abs(complex(beside) - complex(value.real, sign * value.imag)) < 1e-13
