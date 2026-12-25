"""Definite integrals between symbolic limits with a pole near them."""

import pytest
import sympy_bela.sympy as s
from mpmath import mp

y, w, t, a, b = s.symbols("y w t a b")
p, q = s.symbols("p q", positive=True)
r = s.Symbol("r", real=True)
R = s.Rational


def quadrature(f, lo, hi):
    return complex(mp.quad(s.lambdify(y, f, "mpmath"), [complex(lo), complex(hi)]))


@pytest.mark.parametrize(
    ("f", "limits", "good", "bad"),
    [
        ((y - 1) ** -2, (-p, p), [R(1, 2), R(9, 10)], [R(3, 2), 4]),
        ((y - 1) ** -2, (-w, w), [R(-1, 2), s.I / 2], [R(3, 2), -2]),
        ((y - 1) ** -2, (0, r), [-3, R(1, 2)], [R(3, 2), 4]),
        ((y - 1) ** -2, (-r, r), [R(-1, 2), R(1, 2)], [-2, 2]),
        (y**-2, (1 - w, 1 + w), [R(1, 2), R(-1, 2)], [2, -2]),
        (1 / (y + 1), (-p, p), [R(1, 2)], [R(3, 2)]),
        (1 / y, (1, r), [R(1, 2), 3], [-1]),
        (1 / (y**2 - 1), (0, p), [R(1, 2)], [2]),
        (s.sec(y) ** 2, (-p, p), [1, R(3, 2)], [2, 4]),
        (s.sec(y) ** 2, (-w, w), [1, -s.I], [2]),
        (s.tan(y), (0, r), [1, -1], [2, -4]),
        (s.sec(2 * y) ** 2, (0, p), [R(1, 2)], [1, 3]),
    ],
)
def test_value_until_the_pole(f, limits, good, bad):
    (parameter,) = s.sympify(limits[1]).free_symbols
    value = s.integrate(f, (y, *limits))
    for v in good:
        lo, hi = (s.sympify(e).subs(parameter, v) for e in limits)
        at = complex(value.subs(parameter, v).n())
        assert abs(at - quadrature(f, lo, hi)) < 1e-9
    for v in bad:
        assert value.subs(parameter, v).has(s.Integral)


@pytest.mark.parametrize("limits", [(-w, w), (-w, 2 * w), (-r, r), (r, -3 * r)])
def test_pole_always_between(limits):
    assert s.integrate(y**-2, (y, *limits)).has(s.Integral)


def test_pole_between_limits_of_known_sign():
    assert s.integrate(y**-2, (y, -p, p)) is s.oo


@pytest.mark.parametrize(
    ("f", "limits", "value"),
    [
        (y**-2, (p, 2 * p), 1 / (2 * p)),
        (1 / (y + 1), (0, p), s.log(p + 1)),
        (1 / (p + y), (0, q), s.log(p + q) - s.log(p)),
        (1 / (y**2 + 1), (-p, p), 2 * s.atan(p)),
        (s.log(y), (0, p), p * s.log(p) - p),
        (abs(y), (-p, p), p**2),
        (s.sin(y), (0, r), 1 - s.cos(r)),
        (1 / y, (1, t), s.log(t)),
        (y**-2, (a, b), 1 / a - 1 / b),
        ((y - 1) ** -2, (0, w), -1 - 1 / (w - 1)),
    ],
)
def test_no_condition(f, limits, value):
    assert s.integrate(f, (y, *limits)) == value
