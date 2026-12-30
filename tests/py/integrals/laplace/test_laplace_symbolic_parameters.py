"""Transforms with parameters: at each point the answer agrees with its integral."""

import pytest
import sympy_bela.sympy as s
from laplace_quadrature import laplace_integrals

z = s.Symbol("z")
r = s.Symbol("r", real=True)
a, b = s.symbols("a b")
R = s.Rational
POINTS = (R(27, 5), 5 + 2 * s.I)


def assert_pair(f, F):
    positive = s.Symbol("p", positive=True)
    for p, got in zip(POINTS, laplace_integrals(f.subs(r, positive), positive, POINTS, 9.0)):
        expected = complex(F.subs(z, p).n())
        assert abs(got - expected) < 1e-6 * (1 + abs(expected)), (f, F, p)


@pytest.mark.parametrize("positive", [False, True])
@pytest.mark.parametrize(
    "F",
    [
        lambda z, b: 1 / (z * z**b),
        lambda z, b: z / z**b,
        lambda z, b: 1 / (s.sqrt(z) * z**b),
        lambda z, b: z ** (-b) * z ** (-b / 2),
        lambda z, b: 3 / (z**2 * z**b) + 1 / z,
        lambda z, b: 1 / ((z + 1) ** b * s.sqrt(z + 1)),
        lambda z, b: z / (z + 2) ** b,
        lambda z, b: z**2 / (z + 2) ** b,
    ],
)
def test_powers_of_one_base_and_symbolic_exponents(F, positive):
    n = s.Symbol("n", positive=positive or None)
    f, condition = s.inverse_laplace_transform(F(z, n), z, r, noconds=False)
    assert not f.has(s.InverseLaplaceTransform, s.DiracDelta)
    value = R(18, 5)
    assert condition.subs(n, value) == True  # noqa: E712
    assert_pair(f.subs(n, value), F(z, value))


def test_a_factor_s_needs_a_vanishing_initial_value():
    # t**(b - 1) is 0 at t = 0 only for re(b) > 1: at b = 1 there is an impulse.
    c = s.Symbol("c", positive=True)
    _, condition = s.inverse_laplace_transform(z / (z + a) ** c, z, r, noconds=False)
    assert condition == (c > 1)
    f = s.inverse_laplace_transform(z / (z + a), z, r)
    assert f.coeff(s.DiracDelta(r)) == 1


def test_a_positive_integer_power_is_not_zero():
    n = s.Symbol("n", integer=True, positive=True)
    for F in (z**n, (z + 1) ** n):
        f = s.inverse_laplace_transform(F, z, r)
        assert f.has(s.InverseLaplaceTransform) or f.subs(n, 2).has(s.DiracDelta)


@pytest.mark.parametrize(
    "F",
    [
        # Growing faster than every exp(a*s), or as exp(a*s) with a > 0, or with
        # poles in every half-plane: these transform no function on t > 0.
        s.gamma(z),
        s.gamma(z + 1) / z,
        s.gamma(z) ** 2,
        s.gamma(2 * z) * s.exp(-z),
        s.factorial(z),
        s.gamma(z) * s.gamma(z + R(1, 2)) / s.gamma(z + 1),
        s.gamma(z) * 2**z / s.gamma(z + R(3, 2)),
        2**z / z,
        1 / s.sin(z),
        s.tan(z) / z,
    ],
)
def test_two_sided_inverse_is_not_returned(F):
    assert s.inverse_laplace_transform(F, z, r).has(s.InverseLaplaceTransform)


@pytest.mark.parametrize(
    "F",
    [
        s.gamma(z) / s.gamma(z + R(3, 2)),
        s.gamma(z) / (2**z * s.gamma(z + 3)),
    ],
)
def test_one_sided_inverse_by_gamma_functions(F):
    f = s.inverse_laplace_transform(F, z, r)
    assert not f.has(s.InverseLaplaceTransform)
    assert f.subs(r, -R(1, 3)) == 0
    # From a line inside of the quadrature's range the kinks cost digits.
    p = s.Symbol("p", positive=True)
    for q, got in zip(POINTS, laplace_integrals(f.subs(r, p), p, POINTS, 9.0)):
        assert abs(got - complex(F.subs(z, q).n())) < 2e-4


def test_delay_written_as_a_power():
    f = s.inverse_laplace_transform(1 / (2**z * z), z, r)
    assert [f.subs(r, v) for v in (R(-1, 3), R(2, 3), R(3, 4))] == [0, 0, 1]


@pytest.mark.parametrize(
    "F",
    [
        1 / (z**b * (z + 1)),
        1 / (z**b * (z + 1) ** 2),
        1 / (z**b + a),
        z ** (b - 1) / (z**b + a),
        1 / (z**b * (z + a)),
    ],
)
def test_undecided_exponent_is_no_error(F):
    f, condition = s.inverse_laplace_transform(F, z, r, noconds=False)
    if not f.has(s.InverseLaplaceTransform):
        assert condition != False  # noqa: E712


t = s.Symbol("t")


@pytest.mark.parametrize("real", [False, True])
def test_function_that_stops_at_a_parameter(real):
    c = s.Symbol("c", real=real or None)
    for f, expected in (
        (s.Piecewise((1, t < c), (0, True)), (1 - s.exp(-c * z)) / z),
        (s.Heaviside(c - t), (1 - s.exp(-c * z)) / z),
        (
            s.Piecewise((t, t < c), (0, True)),
            (1 - (1 + c * z) * s.exp(-c * z)) / z**2,
        ),
    ):
        F, _, condition = s.laplace_transform(f, t, z)
        assert s.simplify(F - expected) == 0
        assert condition.subs(c, 2) == True  # noqa: E712
        assert condition.subs(c, -2) == False  # noqa: E712


def test_bounds_in_an_undecided_order():
    c = s.Symbol("c", positive=True)
    inside = s.laplace_transform(s.Piecewise((1, (t > 1) & (t < c)), (0, True)), t, z)[0]
    outside = s.laplace_transform(s.Piecewise((0, (t > 1) & (t < c)), (1, True)), t, z)[0]
    for F, sign in ((inside, 1), (outside, -1)):
        F = F if sign == 1 else 1 / z - F
        assert s.simplify(F.subs(c, 3) - (s.exp(-z) - s.exp(-3 * z)) / z) == 0
        assert s.simplify(F.subs(c, R(1, 2))) == 0
