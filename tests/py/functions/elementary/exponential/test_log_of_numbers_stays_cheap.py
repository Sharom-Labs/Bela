"""log asks whether its argument is positive, which must not take a long proof."""

import time

import pytest

from sympy_bela.sympy import I, N, Rational, conjugate, log, pi

z = Rational(5, 13) + 4 * I / 13
w = Rational(-7, 11) + 9 * I / 11


@pytest.mark.parametrize("base", [z, w])
@pytest.mark.parametrize(
    "outer, inner, p, q",
    [(Rational(17, 7), 3, Rational(27, 17), Rational(37, 7)), (Rational(17, 7), Rational(-23, 9), Rational(27, 17), Rational(-43, 9))],
)
def test_nested_logs_of_complex_powers(base, outer, inner, p, q):
    # These took 4 to 12 s.
    start = time.process_time()
    e = log(outer * log(inner * base**p) ** q)
    assert time.process_time() - start < 1
    assert abs(complex(N(e, 15)) - complex(N(e, 30))) < 1e-13


def test_a_negative_product_is_still_found_on_the_cut():
    for k in (3, 5):
        power = Rational(1, k)
        value = log(-((1 + 2 * I) ** power) * conjugate(1 + 2 * I) ** power).evalf(20)
        assert abs(N(value - log(5) / k - I * pi, 20)) < 1e-17
