"""Integrands with pieces whose ends move with a parameter."""

import pytest
import sympy_bela.sympy as s
from mpmath import mp

x, y = s.symbols("x y")
p, q = s.symbols("p q", real=True)
R = s.Rational


@pytest.mark.parametrize(
    "f",
    [
        s.Abs(s.Abs(x) - p),
        s.sign(s.Abs(x) - p),
        s.sqrt(s.Abs(s.Abs(x) - p)),
        s.Piecewise((p - s.Abs(x), 0 <= p - s.Abs(x)), (1, True)),
        s.Abs(x - p) * s.Abs(x + p),
        s.Max(x, p, -x),
        s.Abs(x - 2 * p) + s.sign(x + p),
    ],
)
def test_several_ends(f):
    value = s.integrate(f, (x, -1, 1))
    for at in (-5, R(-3, 4), R(-1, 3), R(1, 5), R(2, 3), 4):
        points = sorted(
            {-1, 1, 0} | {e for e in (float(at), float(-at), float(2 * at)) if abs(e) < 1}
        )
        expected = mp.quad(s.lambdify(x, f.subs(p, at), "mpmath"), points)
        assert abs(complex(s.N(value.subs(p, at).doit())) - expected) < 1e-5


@pytest.mark.parametrize("f", [s.log(s.Abs(x)), 1 / s.sqrt(s.Abs(x)), s.Abs(x)])
def test_a_singular_point_between_symbolic_limits(f):
    value = s.integrate(f, (x, p, q))
    for lo, hi in [(R(-1, 3), R(1, 2)), (1, 2), (-2, -1), (R(1, 2), R(-1, 3))]:
        points = [lo, 0, hi] if lo * hi < 0 else [lo, hi]
        expected = mp.quad(s.lambdify(x, f, "mpmath"), [float(e) for e in points])
        assert abs(complex(s.N(value.subs({p: lo, q: hi}))) - expected) < 1e-6


@pytest.mark.parametrize(
    ("lo", "hi", "expected"),
    [(0, 2, 2 * s.log(2) - 2), (2, 0, 2 - 2 * s.log(2)), (-3, 0, 3 * s.log(3) - 3), (0, 0, 0)],
)
@pytest.mark.parametrize("names", [(p, q), s.symbols("k l")])
def test_a_symbolic_limit_at_the_singular_point(names, lo, hi, expected):
    value = s.integrate(s.log(s.Abs(x)), (x, *names))
    # An integral between symbols that can be complex may stay.
    value = value.subs(dict(zip(names, (lo, hi)))).doit()
    assert s.simplify(value - expected) == 0


@pytest.mark.parametrize(
    "f",
    [
        s.log(s.Abs(x - p)),
        1 / s.sqrt(s.Abs(x - p)),
        s.sign(x - p) * s.log(x),
        s.Abs(x - p),
    ],
)
def test_a_singular_point_at_a_parameter(f):
    value = s.integrate(f, (x, 0, 1))
    for at in (s.Rational(-1, 2), s.Rational(1, 3), s.Rational(3, 2)):
        points = [0, float(at), 1] if 0 < at < 1 else [0, 1]
        expected = mp.quad(s.lambdify(x, f.subs(p, at), "mpmath"), points)
        assert abs(complex(s.N(value.subs(p, at))) - expected) < 1e-6


def test_a_pole_at_a_parameter():
    value = s.integrate(1 / s.Abs(x - p), (x, 0, 1))
    assert value.subs(p, s.Rational(1, 3)) == s.oo
    assert abs(s.N(value.subs(p, -1)) - s.N(s.log(2))) < 1e-12
