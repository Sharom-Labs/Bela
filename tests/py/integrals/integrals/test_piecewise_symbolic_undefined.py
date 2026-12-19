"""Undefined tails must not erase the finite part of a symbolic interval."""

from fractions import Fraction

import pytest
import sympy_bela.sympy as s

POINTS = [Fraction(n, 2) for n in range(-4, 9)]


def rational(value):
    value = Fraction(value)
    return s.Rational(value.numerator, value.denominator)


@pytest.mark.parametrize("degree", [0, 1, 2])
@pytest.mark.parametrize("cutoff", [Fraction(1), Fraction(3, 2)])
@pytest.mark.parametrize("lower", [Fraction(0), Fraction(-1, 2)])
@pytest.mark.parametrize("real", [False, True])
def test_partial_polynomial_integral_preserves_every_defined_endpoint(
    degree, cutoff, lower, real
):
    x, z = s.symbols("x z", **({"real": True} if real else {}))
    f = s.Piecewise((2 * x**degree, x < rational(cutoff)), (s.nan, True))
    forward = s.integrate(f, (x, rational(lower), z))
    backward = s.integrate(f, (x, z, rational(lower)))
    for point in POINTS:
        if point > cutoff:
            assert forward.subs(z, rational(point)) is s.nan
            assert backward.subs(z, rational(point)) is s.nan
        else:
            expected = rational(
                2 * (point ** (degree + 1) - lower ** (degree + 1)) / (degree + 1)
            )
            assert forward.subs(z, rational(point)) == expected
            assert backward.subs(z, rational(point)) == -expected


@pytest.mark.parametrize("coefficients", [(1, 2, 3), (-1, 3, -2), (2, 0, 5)])
def test_nested_partial_piecewise_integrals_match_exact_cumulative_moments(
    coefficients,
):
    x, z = s.symbols("x z", real=True)
    f = s.Piecewise(*[(a, x < i) for i, a in enumerate(coefficients, 1)])
    first = s.integrate(f, (x, 0, z))
    second = s.integrate(f * first.subs(z, x), (x, 0, z))
    for point in POINTS:
        if point > 3:
            assert second.subs(z, rational(point)) is s.nan
            continue
        if point < 0:
            cumulative = coefficients[0] * point
        else:
            cumulative = sum(
                a * max(Fraction(0), min(Fraction(1), point - i))
                for i, a in enumerate(coefficients)
            )
        assert second.subs(z, rational(point)) == rational(cumulative**2 / 2)
    third = s.integrate(f * second.subs(z, x), (x, 0, 3))
    assert third == rational(Fraction(sum(coefficients) ** 3, 6))


def test_direct_primitive_interval_retains_finite_prefix_but_not_undefined_tail():
    x, z = s.symbols("x z", real=True)
    primitive = s.Piecewise((2 * x, x < 1), (s.nan, True))
    value = primitive._eval_interval(x, 0, z)
    for point in POINTS:
        expected = rational(2 * point) if point <= 1 else s.nan
        assert value.subs(z, rational(point)) == expected


@pytest.mark.parametrize("degree", [0, 1, 2])
@pytest.mark.parametrize("bounded", [False, True])
@pytest.mark.parametrize("real", [False, True])
def test_undefined_left_edge_does_not_discard_valid_negative_bounds(
    degree, bounded, real
):
    x, z = s.symbols("x z", **({"real": True} if real else {}))
    domain = (x > -1) & (x < 1) if bounded else x > -1
    f = s.Piecewise((2 * x**degree, domain), (s.nan, True))
    forward = s.integrate(f, (x, 0, z))
    backward = s.integrate(f, (x, z, 0))
    for point in POINTS:
        if point < -1 or bounded and point > 1:
            expected = s.nan
        else:
            expected = rational(2 * point ** (degree + 1) / (degree + 1))
        assert forward.subs(z, rational(point)) == expected
        assert backward.subs(z, rational(point)) == -expected


@pytest.mark.parametrize("domain", ["left", "right", "window"])
def test_both_symbolic_limits_preserve_only_defined_paths(domain):
    x, a, b = s.symbols("x a b", real=True)
    condition = {"left": x < 1, "right": x > -1, "window": (x > -1) & (x < 1)}[domain]
    f = s.Piecewise((2, condition), (s.nan, True))
    formula = s.integrate(f, (x, a, b))
    for lo in [Fraction(-2), Fraction(-1, 2), Fraction(0), Fraction(1, 2), Fraction(2)]:
        for hi in [
            Fraction(-2),
            Fraction(-1, 2),
            Fraction(0),
            Fraction(1, 2),
            Fraction(2),
        ]:
            # Empty paths have no undefined subinterval, even outside the domain.
            valid = lo == hi or (
                (domain == "left" or min(lo, hi) >= -1)
                and (domain == "right" or max(lo, hi) <= 1)
            )
            expected = rational(2 * (hi - lo)) if valid else s.nan
            assert formula.subs({a: rational(lo), b: rational(hi)}) == expected


def test_undefined_interior_gap_cannot_be_crossed_even_with_defined_endpoints():
    x, a, b = s.symbols("x a b", real=True)
    f = s.Piecewise((2, x < -1), (s.nan, x < 1), (3, True))
    formula = s.integrate(f, (x, a, b))
    points = [
        Fraction(-2),
        Fraction(-1),
        Fraction(-1, 2),
        Fraction(0),
        Fraction(1, 2),
        Fraction(1),
        Fraction(2),
    ]
    for lo in points:
        for hi in points:
            if lo == hi:
                expected = s.S.Zero
            elif max(lo, hi) <= -1:
                expected = rational(2 * (hi - lo))
            elif min(lo, hi) >= 1:
                expected = rational(3 * (hi - lo))
            else:
                expected = s.nan
            assert formula.subs({a: rational(lo), b: rational(hi)}) == expected
