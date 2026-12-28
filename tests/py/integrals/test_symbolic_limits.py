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
        (1 / (y**2 + t), (0, 1), [2, R(-3, 2), s.I], [R(-1, 2)]),
        (1 / (y**2 + r), (1, 2), [3, -5, R(-1, 2)], [-2]),
    ],
)
def test_value_until_the_pole(f, limits, good, bad):
    parameter = next(iter((s.sympify(limits[1]) + f).free_symbols - {y}))
    value = s.integrate(f, (y, *limits))
    for v in good:
        lo, hi = (s.sympify(e).subs(parameter, v) for e in limits)
        at = complex(value.subs(parameter, v).n())
        assert abs(at - quadrature(f.subs(parameter, v), lo, hi)) < 1e-9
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


def test_square_root_position():
    value = s.integrate(1 / (y**2 + t), (y, 0, p))
    assert value.subs({t: -1, p: 2}).has(s.Integral)
    for parameters in ({t: 2, p: 3}, {t: -4, p: 1}):
        at = complex(value.subs(parameters).n())
        f = 1 / (y**2 + parameters[t])
        assert abs(at - quadrature(f, 0, parameters[p])) < 1e-9


def test_density_has_no_pole_in_its_support():
    from sympy_bela.sympy.stats import Lomax, Reciprocal, cdf

    assert not cdf(Lomax("X", p, q))(y).has(s.Integral)
    assert not cdf(Reciprocal("X", a, b))(y).has(s.Integral)


@pytest.mark.parametrize("limits", [(0, 1), (1, 2), (-1, 0), (-2, 1)])
@pytest.mark.parametrize("sign", [1, -1])
def test_sign_of_the_square_root(limits, sign):
    f = 1 / (y + sign * s.sqrt(t))
    value = s.integrate(f, (y, *limits))
    for at in (R(1, 4), R(9, 4), 9, -1, s.I):
        pole = -sign * s.sqrt(at)
        inside = pole.is_real and limits[0] <= pole <= limits[1]
        there = value.subs(t, at)
        assert there.has(s.Integral) == bool(inside)
        if not inside:
            assert abs(complex(there.n()) - quadrature(f.subs(t, at), *limits)) < 1e-9


def test_symbolic_power():
    f = (1 + y / p) ** (-q - 1)
    value = s.integrate(f, (y, 0, r))
    assert value.subs({p: 1, q: 1, r: -2}).has(s.Integral)
    at = value.subs({p: 2, q: 1, r: -1})
    assert abs(complex(at.n()) - quadrature(f.subs({p: 2, q: 1}), 0, -1)) < 1e-9
    assert s.integrate(f, (y, 0, a)) == p / q - p / (q * (1 + a / p) ** q)


def test_density_does_not_change_later_integrals():
    from sympy_bela.sympy.stats import Lomax, cdf

    f = (1 + y / p) ** (-q - 1)
    before = s.integrate(f, (y, 0, r))
    cdf(Lomax("X", q, p))
    assert s.integrate(f, (y, 0, r)) == before
    assert before.has(s.Integral)


def test_imaginary_pole():
    value = s.integrate(t / (y**2 + t**2), (y, a, b))
    assert not value.has(s.Integral, s.Piecewise)


@pytest.mark.parametrize(
    ("f", "limits"),
    [
        (s.sqrt(w**2 - y**2), (-w, w)),
        (1 / s.sqrt(w**2 - y**2), (-w, w)),
        (s.sqrt(w**2 + y**2), (-w, w)),
        (y * s.sqrt(w * y - y**2), (0, w)),
        (s.sqrt((y - w) * (2 * w - y)), (w, 2 * w)),
        (s.sqrt(w - y**2), (-s.sqrt(w), s.sqrt(w))),
        (s.sqrt(w**2 * y - y**2), (0, w**2)),
        (s.sqrt(w - y**2), (0, s.sqrt(w))),
        (s.sqrt(y) * s.sqrt(w - y), (0, w)),
        ((w ** R(2, 3) - y ** R(2, 3)) ** R(3, 2), (0, w)),
        (1 / s.sqrt(w - y**2), (0, s.sqrt(w))),
        (y**2 * s.sqrt(w - y**2), (0, s.sqrt(w))),
    ],
)
def test_limits_proportional_to_a_parameter(f, limits):
    value = s.integrate(f, (y, *limits))
    for at in (R(3, 2), R(-5, 4), 1 + s.I, s.I - 2):
        lo, hi = (s.sympify(e).subs(w, at) for e in limits)
        # The singular ends of the path limit the quadrature to some digits.
        assert (
            abs(complex(value.subs(w, at).n()) - quadrature(f.subs(w, at), lo, hi))
            < 1e-7
        )


@pytest.mark.parametrize(
    ("f", "start", "value"),
    [
        (1 / (y * s.log(y) ** 2), 2, 1 / s.log(2)),
        (1 / (y * s.log(y) ** R(3, 2)), 2, 2 / s.sqrt(s.log(2))),
        (1 / (y * (1 + s.log(y)) ** 2), 1, 1),
        (1 / (y * s.log(2 * y) ** 2), 1, 1 / s.log(2)),
        (1 / (y * s.log(y) * s.log(s.log(y)) ** 2), 3, 1 / s.log(s.log(3))),
    ],
)
def test_slow_decay_by_logarithms(f, start, value):
    assert s.integrate(f, (y, start, s.oo)) == value
    assert s.integrate(f, (y, s.oo, start)) == -value
    assert s.integrate(f.subs(y, -y), (y, -s.oo, -start)) == value


def test_parameter_that_cancels():
    value = s.integrate(1 / s.sqrt(w - y**2), (y, -s.sqrt(w), s.sqrt(w)))
    assert [value.subs(w, at) for at in (2, -2, 0)] == [s.pi, s.pi, 0]


@pytest.mark.parametrize(
    ("f", "value"),
    [
        (1 / (y**2 * s.sqrt(y**2 - w**2)), 1 / w**2),
        (s.sqrt(y**2 - w**2) / y**4, 1 / (3 * w**2)),
        (1 / (y**2 * s.sqrt(y**2 + w**2)), (s.sqrt(2) - 1) / w**2),
    ],
)
def test_value_at_infinity_beside_a_parameter(f, value):
    there = s.integrate(f, (y, w, s.oo))
    for at in (2, R(3, 5)):
        assert s.simplify(there.subs(w, at) - value.subs(w, at)) == 0


@pytest.mark.parametrize(
    ("f", "at", "limit"),
    [
        (s.sqrt(y**2 + w) / s.sqrt(y**2 + 1), s.oo, 1),
        (s.exp(s.sqrt(y**2 + w) - y), s.oo, 1),
        ((s.exp(y) + w) ** (1 / y), s.oo, s.E),
        (y * s.sqrt(w + 1 / y**2), 0, 1),
    ],
)
def test_indeterminate_ends_beside_a_parameter(f, at, limit):
    assert s.simplify(f._eval_interval(y, at, 1) - f.subs(y, 1) + limit) == 0
