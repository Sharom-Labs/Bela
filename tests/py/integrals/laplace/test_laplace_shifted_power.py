"""Shifted affine powers: exact polynomial and independent integral witnesses."""

import math
from fractions import Fraction

import mpmath as mp
import pytest
import sympy_bela.sympy as s


@pytest.fixture(scope="module")
def family():
    t, z = s.symbols("t z")
    a, b, n = s.symbols("a b n", positive=True)
    result, plane, condition = s.laplace_transform((a * t + b) ** n, t, z)
    assert plane == 0 and condition == s.S.true
    return (a, b, n, z), result


@pytest.mark.parametrize(
    "scale", [Fraction(1, 2), Fraction(1), Fraction(2), Fraction(3)]
)
@pytest.mark.parametrize("shift", [Fraction(1, 3), Fraction(2)])
@pytest.mark.parametrize("power", [Fraction(5, 4), Fraction(7, 3)])
@pytest.mark.parametrize("rate", [1, 3])
def test_affine_power_transform_matches_independent_quadrature(
    family, scale, shift, power, rate
):
    variables, result = family
    rational = lambda v: s.Rational(v.numerator, v.denominator)
    evaluated = result.subs(
        dict(zip(variables, [rational(scale), rational(shift), rational(power), rate]))
    ).evalf(35)
    with mp.workdps(40):
        a, b, n = [mp.mpf(v.numerator) / v.denominator for v in [scale, shift, power]]
        expected = mp.quad(
            lambda t: (a * t + b) ** n * mp.exp(-rate * t), [0, 1, mp.inf]
        )
        assert mp.almosteq(mp.mpf(str(evaluated)), expected, rel_eps=mp.mpf("1e-30"))


@pytest.mark.parametrize("parameter", [s.Rational(1, 2), s.Integer(2), s.Integer(3)])
@pytest.mark.parametrize("rate", [1, 3])
@pytest.mark.parametrize(
    "kind", ["root_exact", "root_float", "polynomial", "fractional"]
)
def test_reciprocal_square_root_and_polynomial_denominator_integrals(
    parameter, rate, kind
):
    t, z = s.symbols("t z")
    a, n = s.symbols("a n", positive=True)
    degree = s.Rational(5, 4) if kind == "fractional" else s.Integer(5)
    if kind.startswith("root"):
        power = s.Rational(3, 2) if kind == "root_exact" else 1.5
        function = 1 / (a * s.sqrt(t) + t**power)
    else:
        function = t**n / (t + a)
    with mp.workdps(40):
        value = mp.mpf(str(parameter)) if parameter.is_Integer else mp.mpf(1) / 2
        result, plane, condition = s.laplace_transform(function, t, z)
        assert plane == 0 and condition == s.S.true
        evaluated = result.subs({a: parameter, z: rate, n: degree}).evalf(35)
        if kind.startswith("root"):
            # t=u**2 removes the integrable endpoint singularity.
            expected = mp.quad(
                lambda u: 2 * mp.exp(-rate * u * u) / (value + u * u), [0, 1, mp.inf]
            )
        else:
            expected = mp.quad(
                lambda t: (
                    t ** (mp.mpf(5) / 4 if kind == "fractional" else 5)
                    * mp.exp(-rate * t)
                    / (t + value)
                ),
                [0, 1, mp.inf],
            )
        assert mp.almosteq(mp.mpf(str(evaluated)), expected, rel_eps=mp.mpf("1e-30")), (
            kind
        )


@pytest.mark.parametrize("power", [1, 2, 3])
def test_symbolic_family_agrees_exactly_with_polynomial_moments(family, power):
    variables, result = family
    scale, shift, rate = 2, 3, 2
    expected = sum(
        Fraction(
            math.comb(power, k) * scale**k * shift ** (power - k) * math.factorial(k),
            rate ** (k + 1),
        )
        for k in range(power + 1)
    )
    evaluated = result.subs(
        dict(zip(variables, [scale, shift, power, rate]))
    ).simplify()
    assert evaluated == s.Rational(expected.numerator, expected.denominator)
