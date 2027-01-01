"""Parts of a value that come from an argument tiny beside 1."""

from sympy_bela.sympy import I, N, Rational, acot, acoth, lowergamma


def close(value, expected):
    return abs(value - expected) <= abs(expected) * 1e-13


def test_acoth_beside_zero_keeps_its_real_part():
    # acoth(x) = x - I*pi/2 + O(x**3) for a small x > 0
    real, _ = N(acoth(Rational(1, 10**25))).as_real_imag()
    assert close(real, 1e-25)


def test_acot_of_a_tiny_imaginary_number():
    # acot(I*y) = -I*acoth(y), so the imaginary part is -y
    _, imaginary = N(acot(I / 10**25)).as_real_imag()
    assert close(imaginary, -1e-25)


def test_lowergamma_of_a_tiny_imaginary_order():
    # lowergamma(z, 2) = 1/z + log(2) - Ein(2) + O(z)
    real, imaginary = N(lowergamma(I / 10**50, 2)).as_real_imag()
    assert close(real, LOG_2_LESS_EIN_2)
    assert close(imaginary, -1e50)


# log(2) - Ein(2), Ein(2) the integral of (1 - exp(-t))/t from 0 to 2
LOG_2_LESS_EIN_2 = -0.626116175609594
