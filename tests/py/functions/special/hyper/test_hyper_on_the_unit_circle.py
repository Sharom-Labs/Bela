"""Values of `hyper` with one more numerator parameter than denominator ones,
where the absolute value of the argument is 1 or slightly more."""

import pytest
import sympy_bela.sympy as s

half = s.Rational(1, 2)
# Clausen's formula, with 4*m*(1 - m) = -1.
squared = (2 * s.elliptic_k((1 - s.sqrt(2)) / 2) / s.pi) ** 2


@pytest.mark.parametrize(
    ("function", "value"),
    [
        (s.hyper((1, 1, 1), (2, 2), -1), s.pi**2 / 12),
        (s.hyper((1, 1, 1, 1), (2, 2, 2), -1), 3 * s.zeta(3) / 4),
        (s.hyper((half, half, half), (1, 1), -1), squared),
        (s.hyper((1, 1, 1), (2, 2), s.I), s.polylog(2, s.I) / s.I),
        (
            s.hyper((1, 1, 1), (2, 2), -s.Rational(21, 20)),
            -s.polylog(2, -s.Rational(21, 20)) * s.Rational(20, 21),
        ),
    ],
)
@pytest.mark.parametrize("digits", [15, 40])
def test_the_value_is_found(function, value, digits):
    found = s.N(function, digits)
    assert found.is_number and not found.has(s.hyper)
    assert abs(found - s.N(value, digits + 5)) < s.Float(10) ** (1 - digits)
