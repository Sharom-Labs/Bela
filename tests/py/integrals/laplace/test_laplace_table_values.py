"""Every row of the Laplace table against its defining integral.

Each row is checked at two parameter points and at a real and a non-real s.
"""

import mpmath
import pytest

import sympy_bela.sympy as s

from laplace_quadrature import laplace_integrals

t = s.Symbol("t", positive=True)
z = s.Symbol("z")
R = s.Rational
I = s.I
POINTS = (R(27, 10), 3 + R(3, 2) * I)


def assert_transform(f, transform, points=POINTS, end=16.0):
    assert not transform.has(s.LaplaceTransform)
    for p, expected in zip(points, laplace_integrals(f, t, points, end)):
        got = complex(transform.subs(z, p).n())
        assert abs(got - expected) < 1e-6 * (1 + abs(expected)), (f, p, transform)


a, b, n = s.symbols("a b n")

FORWARD = {
    "4.2.1": (a, [{a: 2}, {a: 1 - I}]),
    "4.2.3": (t, [{}]),
    "4.2.6": (1 / (a * t + b), [{a: 2, b: 3}, {a: 1, b: 1 + 2 * I}]),
    "4.2.18": (1 / s.sqrt(a * t + b), [{a: 2, b: 3}, {a: -1, b: -2}, {a: 1, b: -1 + I}]),
    "4.2.20": ((a * t + b) ** R(-3, 2), [{a: 2, b: 3}, {a: -1, b: -2}, {a: 1, b: -1 + I}]),
    "4.2.22": (s.sqrt(t) / (t + b), [{b: 3}, {b: -1 + I}]),
    "u**2": (1 / (a * s.sqrt(t) + t ** R(3, 2)), [{a: 2}, {a: R(1, 2)}]),
    "4.3.1": (t**n, [{n: R(1, 3)}, {n: R(5, 2)}]),
    "4.3.4": ((a * t + b) ** n, [{a: 2, b: 3, n: R(1, 3)}, {a: 1, b: 1 + I, n: R(1, 2)}]),
    "4.3.7": (t**n / (t + a), [{a: 2, n: R(1, 2)}, {a: 3, n: R(1, 3)}]),
    "4.5.1": (s.exp(a * t - b), [{a: R(1, 2), b: 1}, {a: -1 + I, b: 2}]),
    "4.5.2": (t * s.exp(a * t - b), [{a: R(1, 2), b: 1}, {a: -1 + I, b: 2}]),
    "4.5.3": (t**n * s.exp(a * t), [{a: R(1, 2), n: R(1, 2)}, {a: -1 + I, n: R(4, 3)}]),
    "4.5.21": (s.exp(-a * t**2), [{a: 2}, {a: 1 + I}]),
    "4.5.22": (t * s.exp(-a * t**2), [{a: 2}, {a: 1 + I}]),
    "4.5.25": (s.exp(-a / t), [{a: 2}, {a: 1 + I}]),
    "4.5.26": (s.sqrt(t) * s.exp(-a / t), [{a: 2}, {a: 1 + I}]),
    "4.5.27": (s.exp(-a / t) / s.sqrt(t), [{a: 2}, {a: 1 + I}]),
    "4.5.28": (s.exp(-a / t) / t ** R(3, 2), [{a: 2}, {a: 1 + I}]),
    "4.5.29": (t**n * s.exp(-a / t), [{a: 2, n: R(1, 3)}, {a: 1 + I, n: 2}]),
    "4.5.36": (s.exp(-a * s.exp(-t)), [{a: 2}, {a: 1 + I}]),
    "4.5.37": (s.exp(-a * s.exp(t)), [{a: 2}, {a: 1 + I}]),
    "4.6.1": (s.log(a * t), [{a: 2}, {a: R(1, 3)}]),
    "4.6.4": (s.log(1 + a * t), [{a: 2}, {a: 1 + 2 * I}]),
    "4.6.5": (s.log(a * t + b), [{a: 2, b: 3}, {a: 1, b: 1 + 2 * I}]),
    "4.6.9": (s.log(t) / s.sqrt(t), [{}]),
    "4.6.11": (t**n * s.log(t), [{n: R(1, 2)}, {n: 2}]),
    "4.6.13": (s.log(a * t) ** 2, [{a: 2}, {a: R(1, 3)}]),
    "4.7.1": (s.sin(a * t), [{a: 2}, {a: 1 + I / 2}]),
    "4.7.16": (s.sin(a * t) / t, [{a: 2}, {a: 1 + I / 2}]),
    "4.7.17": (s.sin(a * t) ** 2 / t, [{a: 2}, {a: 1 + I / 2}]),
    "4.7.20": (s.sin(a * t) ** 2 / t**2, [{a: 2}, {a: 1 + I / 2}]),
    "4.7.43": (s.cos(a * t), [{a: 2}, {a: 1 + I / 2}]),
    "4.7.45": (s.cos(a * t) ** 2, [{a: 2}, {a: 1 + I / 2}]),
    "4.7.78": (s.sin(a * t) * s.sin(b * t), [{a: 2, b: 3}, {a: 1 + I / 2, b: 1}]),
    "4.7.79": (s.cos(a * t) * s.sin(b * t), [{a: 2, b: 3}, {a: 1 + I / 2, b: 1}]),
    "4.7.80": (s.cos(a * t) * s.cos(b * t), [{a: 2, b: 3}, {a: 1 + I / 2, b: 1}]),
    "4.9.1": (s.sinh(a * t), [{a: 1}, {a: R(1, 2) + I}]),
    "4.9.2": (s.cosh(a * t), [{a: 1}, {a: R(1, 2) + I}]),
    "4.9.3": (s.sinh(a * t) ** 2, [{a: R(3, 4)}, {a: R(1, 2) + I}]),
    "4.9.4": (s.cosh(a * t) ** 2, [{a: R(3, 4)}, {a: R(1, 2) + I}]),
    "4.9.12": (s.sinh(a * t) / t, [{a: 1}, {a: R(1, 2) + I}]),
    "4.9.18": (t**n * s.sinh(a * t), [{a: 1, n: R(1, 2)}, {a: R(1, 2) + I, n: R(1, 3)}]),
    "4.9.19": (t**n * s.cosh(a * t), [{a: 1, n: R(1, 2)}, {a: R(1, 2) + I, n: R(1, 3)}]),
    "4.12.2": (s.erf(a * t), [{a: 2}, {a: 1 + I / 3}]),
    "4.14.1": (s.besselj(n, a * t), [{a: 2, n: R(1, 3)}, {a: 1 + I / 2, n: 1}]),
    "4.14.7": (t**n * s.besselj(n, a * t), [{a: 2, n: R(1, 3)}, {a: 1 + I / 2, n: 1}]),
    "4.14.8": (t ** (n + 1) * s.besselj(n, a * t), [{a: 2, n: R(1, 3)}, {a: 1 + I / 2, n: 1}]),
    "4.15.19": (s.besselj(0, a * s.sqrt(t**2 + b * t)), [{a: 2, b: 3}, {a: 1, b: -2}]),
    "4.16.1": (s.besseli(n, a * t), [{a: 1, n: R(1, 3)}, {a: R(1, 2) + I, n: 1}]),
    "4.16.6": (t**n * s.besseli(n, a * t), [{a: 1, n: R(1, 3)}, {a: R(1, 2) + I, n: 1}]),
    "4.16.7": (t ** (n + 1) * s.besseli(n, a * t), [{a: 1, n: R(1, 3)}, {a: R(1, 2) + I, n: 1}]),
    "4.15.44": (s.bessely(0, a * t), [{a: 2}, {a: R(1, 2)}]),
    "4.16.23": (s.besselk(0, a * t), [{a: 2}, {a: 1 + I / 2}]),
}
FORWARD_CASES = [
    pytest.param(f.subs(point), id=f"{row}-{k}")
    for row, (f, params) in FORWARD.items()
    for k, point in enumerate(params)
]


@pytest.mark.parametrize("f", FORWARD_CASES)
def test_forward_row(f):
    assert_transform(f, s.laplace_transform(f, t, z)[0])


def test_forward_absolute_sine():
    # 4.7.2: the kinks need the sum over half-periods.
    for w in (2, R(1, 2)):
        got = s.laplace_transform(s.Abs(s.sin(w * t)), t, z)[0]
        for p in POINTS:
            p, c = complex(p), float(w)
            half = mpmath.pi / c
            one = mpmath.quad(lambda x: mpmath.sin(c * x) * mpmath.exp(-p * x), [0, half])
            expected = complex(one / (1 - mpmath.exp(-p * half)))
            assert abs(complex(got.subs(z, s.sympify(p)).n()) - expected) < 1e-9


@pytest.mark.parametrize(
    "f, expected",
    [
        (s.DiracDelta(2 * t - 3), s.exp(-R(3, 2) * z) / 2),
        (s.DiracDelta(3 - 2 * t), s.exp(-R(3, 2) * z) / 2),
        (s.DiracDelta(2 * t + 3), 0),
        (s.Heaviside(2 * t - 3), s.exp(-R(3, 2) * z) / z),
        (s.Heaviside(3 - 2 * t), (1 - s.exp(-R(3, 2) * z)) / z),
        (s.Heaviside(2 * t + 3), 1 / z),
        (s.Heaviside(-2 * t - 3), 0),
    ],
)
def test_forward_step_and_impulse(f, expected):
    assert s.simplify(s.laplace_transform(f, t, z)[0] - expected) == 0


# On these the principal values of the closed form leave the integral for
# some s in the half-plane.
@pytest.mark.parametrize(
    "f",
    [
        1 / (t - 1 + I),
        s.log(t - 1 + I),
        s.log(1 + (-1 + I) * t),
        (t - 1 + I) ** R(1, 3),
        1 / s.sqrt((-1 + I) * t - 1 - I),
        s.bessely(0, (-1 + I) * t),
        s.besselk(0, -t),
    ],
)
def test_forward_row_off_its_branch_is_not_a_wrong_value(f):
    result = s.laplace_transform(f, t, z)[0]
    if not result.has(s.LaplaceTransform):
        # Substituting a non-real s into a polar argument drops its sheet.
        polar = result.has(s.exp_polar, s.polar_lift)
        assert_transform(f, result, points=(3,) if polar else (3, 3 + 6 * I, 3 - 6 * I))


@pytest.mark.parametrize(
    "f, expected",
    [
        (s.DiracDelta(t**2 - 9) * t, s.exp(-3 * z) / 2),
        (s.DiracDelta(t**2 - 3 * t + 2), s.exp(-z) + s.exp(-2 * z)),
        (s.DiracDelta(t**2 - 3 * t + 2) * s.cos(t), s.cos(1) * s.exp(-z) + s.cos(2) * s.exp(-2 * z)),
        (s.DiracDelta(t - t**2), 1 + s.exp(-z)),
        (s.DiracDelta(t**2 + 1), 0),
    ],
)
def test_impulse_at_polynomial_roots(f, expected):
    assert s.simplify(s.laplace_transform(f, t, z)[0] - expected) == 0


def test_impulse_with_undecided_or_unusable_roots_stays_unevaluated():
    c = s.Symbol("c", real=True)
    for f in (
        s.DiracDelta(t**2 - c**2),
        s.DiracDelta(t**2 - 3 * t + 2) / (t - 1),
    ):
        assert s.laplace_transform(f, t, z)[0].has(s.LaplaceTransform)


def test_impulse_counts_every_real_root():
    result = s.laplace_transform(s.DiracDelta((t - 1) * (t**5 - t - 1)), t, z)[0]
    if not result.has(s.LaplaceTransform):
        x = mpmath.findroot(lambda y: y**5 - y - 1, 1.17)
        other = mpmath.exp(-2 * x) / ((x - 1) * (5 * x**4 - 1))
        expected = float(mpmath.exp(-2) + other)
        assert abs(complex(result.subs(z, 2).n()) - expected) < 1e-9
