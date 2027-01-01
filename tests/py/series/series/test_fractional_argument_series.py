"""Series of functions whose argument has fractional powers, or isn't real.

The expected terms are the Taylor terms of the outer function in its argument,
`f(a + w) = f(a) + f'(a)*w + f''(a)*w**2/2 + ...`, written out by hand. SymPy
drops the fractional powers.
"""

import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
R = s.Rational
sin1, cos1 = s.sin(1), s.cos(1)

CASES = [
    (s.sin(s.sqrt(x) + 1), 1, sin1 + s.sqrt(x) * cos1),
    (
        s.sin(s.sqrt(x) + 1),
        2,
        sin1 + s.sqrt(x) * cos1 - x * sin1 / 2 - x ** R(3, 2) * cos1 / 6,
    ),
    (s.sin(1 + x ** R(3, 2)), 2, sin1 + x ** R(3, 2) * cos1),
    (x * s.sin(s.sqrt(x) + 1), 2, x * sin1 + x ** R(3, 2) * cos1),
    (s.erf(1 + s.sqrt(x)), 1, s.erf(1) + 2 * s.exp(-1) / s.sqrt(s.pi) * s.sqrt(x)),
    (s.gamma(1 + s.sqrt(x)), 1, 1 - s.EulerGamma * s.sqrt(x)),
    (
        s.besselj(0, 1 + s.sqrt(x)),
        1,
        s.besselj(0, 1) - s.besselj(1, 1) * s.sqrt(x),
    ),
    # integer powers only: as before
    (s.sin(1 + x), 3, sin1 + x * cos1 - x**2 * sin1 / 2),
    (s.sin(s.sqrt(1 + x)), 2, sin1 + x * cos1 / 2),
    # sign(z) = z/Abs(z)
    (s.sign(1 + s.I * x), 3, 1 + s.I * x - x**2 / 2),
    (s.sign(1 + x), 3, None),
]


@pytest.mark.parametrize("f, n, terms", CASES)
def test_terms(f, n, terms):
    result = s.series(f, x, 0, n)
    if terms is None:
        assert result == 1
        return
    assert s.expand(result.removeO() - terms) == 0
    assert result.getO() == s.O(x**n)


def test_point_with_infinite_derivative_is_no_taylor_center():
    f = s.asin(1 + s.sqrt(x))
    try:
        result = s.series(f, x, 0, 1).removeO()
    except (s.PoleError, NotImplementedError):
        return
    point = s.Float("1e-12", 30)
    assert abs(s.N((f - result).subs(x, point))) < 1e-9


@pytest.mark.parametrize(
    "f",
    [
        s.besselj(0, 1 + s.sqrt(x)),
        s.besseli(0, 1 + x ** R(3, 2)),
        s.airyai(1 + s.sqrt(x)),
        s.Ei(1 + s.sqrt(x)),
        s.hyper([1], [2], 1 + s.sqrt(x)),
        s.Si(1 + s.sqrt(x)),
    ],
)
def test_functions_whose_values_are_not_known_to_be_finite(f):
    point = R(1, 10**8)
    difference = (s.series(f, x, 0, 2).removeO() - f).subs(x, point)
    # The terms up to x**(3/2) leave a multiple of x**2.
    assert abs(s.N(difference, 25)) < 1e-14
