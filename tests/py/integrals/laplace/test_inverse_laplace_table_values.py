"""Every row of the inverse Laplace table, transformed forward by quadrature.

Each row is checked at two parameter points and at a real and a non-real s.
"""

import pytest
import sympy_bela.sympy as s
from laplace_quadrature import laplace_integrals

t = s.Symbol("t", positive=True)
z = s.Symbol("z")
R = s.Rational
q = s.sqrt
POINTS = (R(27, 5), 5 + 2 * s.I)
a, b, c = s.symbols("a b c")

# a*sqrt(z) + b with a != 1 finds a scale lost from a row.
UNIT = [{a: 1, b: R(4, 5)}, {a: 2, b: 3}]

ROWS = {
    "power": (1 / (z + b) ** a, [{a: R(5, 3), b: 2}, {a: R(1, 2), b: -1}]),
    "s power": (1 / z**a, [{a: R(7, 3)}, {a: R(1, 2)}]),
    "s*power": (1 / (z * (z + b) ** a), [{a: R(3, 2), b: 2}, {a: R(3, 2), b: -2}]),
    "biquadratic": (
        1 / (a * z**2 + b) ** 2,
        [{a: 1, b: 3}, {a: 2, b: 3}, {a: 1, b: -3}],
    ),
    "biquadratic z": (z / (a * z**2 + b) ** 2, [{a: 1, b: 4}, {a: 2, b: 3}]),
    "quadratic": (1 / (z**2 + a * z + b) ** 2, [{a: 2, b: 5}, {a: 1, b: 1}]),
    "cube": (1 / (a * z**2 + b) ** 3, [{a: 1, b: 3}, {a: 2, b: 3}]),
    "root -1": (1 / (a * q(z) + b), UNIT),
    "root -2": (1 / (a * q(z) + b) ** 2, UNIT),
    "root -3": (1 / (a * q(z) + b) ** 3, UNIT),
    "root -4": (1 / (a * q(z) + b) ** 4, UNIT),
    "bessel": (1 / q(a * z**2 + b), [{a: 1, b: 2}, {a: 2, b: 3}, {a: 2, b: -3}]),
    "sqrt/root**3": (q(z) / (a * q(z) + b) ** 3, UNIT),
    "sqrt(2z)/root**3": (q(2 * z) / (a * q(z) + b) ** 3, UNIT),
    "sqrt/linear": (
        q(c * z + 1) / (a * z + b),
        [{a: 1, b: 3, c: 2}, {a: 2, b: -3, c: 1}],
    ),
    "1/linear/sqrt(z)": (1 / ((a * z + b) * q(2 * z)), [{a: 1, b: -2}, {a: 2, b: 3}]),
    "1/linear/sqrt": (1 / ((a * z + b) * q(2 * z + 1)), [{a: 1, b: -2}, {a: 2, b: 3}]),
    "1/z/root": (1 / (3 * z * (a * q(z) + b)), UNIT),
    "1/sqrt/root": (1 / (q(2 * z) * (a * q(z) + b)), UNIT),
    "1/z**(3/2)/root": (1 / ((3 * z) ** R(3, 2) * (a * q(z) + b)), UNIT),
    "1/z/root**2": (1 / (3 * z * (a * q(z) + b) ** 2), UNIT),
    "1/sqrt/root**2": (1 / (q(2 * z) * (a * q(z) + b) ** 2), UNIT),
    "1/sqrt/root**3": (1 / (q(2 * z) * (a * q(z) + b) ** 3), UNIT),
    "sqrt/linear/root": (q(2 * z) / ((3 * z - 6) * (a * q(z) + b)), UNIT),
    "conjugate": ((a * q(z) - b) / (z * (a * q(z) + b)), UNIT),
    "conjugate**2": ((3 * a * q(z) - 3 * b) ** 2 / (z * (a * q(z) + b) ** 2), UNIT),
    "conjugate**3": ((a * q(z) - b) ** 3 / (z * (a * q(z) + b) ** 3), UNIT),
    "1/z/linear/sqrt": (1 / (z * (a * z - b) * q(2 * z)), UNIT),
    "1/linear/root/sqrt": (1 / ((3 * z - 6) * (a * q(z) + b) * q(2 * z)), UNIT),
}


@pytest.mark.parametrize(
    "f",
    [
        pytest.param(f.subs(point), id=f"{row}-{k}")
        for row, (f, points) in ROWS.items()
        for k, point in enumerate(points)
    ],
)
def test_inverse_row(f):
    assert_inverse(f, evaluated=True)


@pytest.mark.parametrize(
    "f",
    [
        # A fractional power of a negative leading coefficient.
        1 / q(3 - 4 * z**2),
        1 / q(1 - z),
        1 / ((z + 1) * q(2 - z)),
        # The shifted square root needs a second error function.
        1 / (z * (z - 1) * q(z + 2)),
        1 / (z * (z + 1) * q(z + 2)),
        # Not z**(3/2) in the whole half-plane.
        q(z**3) / (q(z) + 1) ** 3,
        # Equal rates.
        q(z) / ((z - 4) * (q(z) + 2)),
        z / (q(z) + 1) ** 4,
    ],
)
def test_near_row_is_not_a_wrong_value(f):
    assert_inverse(f, evaluated=False)


def assert_inverse(f, evaluated):
    result = s.inverse_laplace_transform(f, z, t)
    if not evaluated and result.has(s.InverseLaplaceTransform):
        return
    assert not result.has(s.InverseLaplaceTransform)
    for p, got in zip(POINTS, laplace_integrals(result, t, POINTS, 9.0)):
        expected = complex(f.subs(z, p).n())
        assert abs(got - expected) < 1e-6 * (1 + abs(expected)), (f, p, result)


def test_undecided_order_or_scale_stays_unevaluated():
    x, y = s.symbols("x y")
    assert s.inverse_laplace_transform(1 / q(x * z + 1), z, t).has(
        s.InverseLaplaceTransform
    )
    s.inverse_laplace_transform(1 / ((q(z) + x) * (q(z) + y)), z, t)


@pytest.mark.parametrize(
    "f, expected",
    [
        (z / q(z**2 + 1), s.DiracDelta(t) - s.besselj(1, t)),
        (
            z**2 / q(z**2 + 1),
            s.DiracDelta(t, 1) - s.besselj(0, t) / 2 + s.besselj(2, t) / 2,
        ),
    ],
)
def test_derivative_rule_keeps_initial_values(f, expected):
    r = s.Symbol("r", real=True)
    got = s.inverse_laplace_transform(f, z, r)
    impulses = [
        d for d in (s.DiracDelta(r), s.DiracDelta(r, 1)) if expected.subs(t, r).has(d)
    ]
    for d in impulses:
        assert got.expand().coeff(d) == 1
    smooth = got.expand() - sum(impulses)
    for v in (R(1, 2), 3):
        want = expected.replace(s.DiracDelta, lambda *_: s.S.Zero).subs(t, v)
        assert abs(smooth.subs(r, v).n() - want.n()) < 1e-12


def test_derivative_rule_below_a_time_shift():
    r = s.Symbol("r", real=True)
    got = s.inverse_laplace_transform(z * s.exp(-z) / q(z**2 + 1), z, r).expand()
    assert got.coeff(s.DiracDelta(r - 1)) == 1
    assert got.subs(r, R(1, 2)) == 0
    assert abs(got.subs(r, 3).n() + s.besselj(1, 2).n()) < 1e-12


def test_undefined_function_keeps_its_initial_value():
    f = s.Function("f")
    r = s.Symbol("r", real=True)
    image = s.LaplaceTransform(f(r), r, z)
    got = s.inverse_laplace_transform(z * image, z, r)
    assert (
        s.expand(got - s.Derivative(f(r), r) * s.Heaviside(r) - f(0) * s.DiracDelta(r))
        == 0
    )


def test_power_with_a_symbolic_positive_exponent():
    b = s.Symbol("b", positive=True)
    p, t = s.Symbol("p"), s.Symbol("t", positive=True)
    value = s.inverse_laplace_transform(1 / (p * (2 * p + 3) ** b), p, t)
    # b = 1: (1 - exp(-3*t/2))/3
    at_one = value.subs({b: 1, t: 2})
    if not at_one.has(s.InverseLaplaceTransform):
        assert abs(complex(at_one.n()) - (1 - float(s.exp(-3).n())) / 3) < 1e-10
