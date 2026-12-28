"""Indefinite integrals in a symbol with a sign: only its values on the line
count, also where the integrand has a cut there."""

import mpmath
import pytest
import sympy_bela.sympy as s

n = s.Symbol("n", negative=True)
r = s.Symbol("r", real=True)
R = s.Rational


@pytest.mark.parametrize(
    "f, x",
    [
        (n ** R(1, 3) * s.exp(n), n),
        (n ** R(-1, 3) * s.exp(2 * n), n),
        (n ** R(1, 4) * s.sqrt(1 - n), n),
        (r ** R(1, 4) * s.Abs(r) ** R(1, 3) / s.sqrt(r**4 + 1), r),
    ],
)
def test_differences_are_the_integral(f, x):
    answer = s.integrate(f, x)
    if answer.has(s.Integral):
        return
    low, high = R(-13, 5), R(-2, 3)
    wanted = mpmath.quad(
        lambda t: mpmath.mpmathify(complex(s.N(f.subs(x, R(str(t)))))),
        [float(low), float(high)],
        maxdegree=4,
    )
    got = complex(s.N(answer.subs(x, high) - answer.subs(x, low)))
    assert abs(got - complex(wanted)) < 1e-7


def test_power_and_exponential_for_a_negative_symbol():
    answer = s.integrate(n ** R(1, 3) * s.exp(n), n)
    assert answer == s.root(-1, 3) * s.uppergamma(R(4, 3), -n)


x = s.Symbol("x")


@pytest.mark.parametrize(
    "f, low, high, value",
    [
        (1 / (x - s.I), -s.oo, 0, -s.oo + s.I * s.pi / 2),
        (1 / (x + s.I), -s.oo, -1, -s.oo - s.I * s.pi / 4),
        (1 / x + 1 / (x + s.I), 0, 1, s.oo - s.I * s.pi / 4),
    ],
)
def test_imaginary_part_beside_infinity(f, low, high, value):
    assert s.integrate(f, (x, low, high)) == value
