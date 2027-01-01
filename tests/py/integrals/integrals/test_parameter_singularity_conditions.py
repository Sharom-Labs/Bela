"""A singularity of the antiderivative at a parameter-dependent point gives a
conditional answer: F(b) - F(a) while the point stays outside the interval,
the unevaluated integral otherwise (T0451 F9 follow-up)."""

import mpmath as mp
import pytest
import sympy_bela.sympy as s


def test_reciprocal_shift_is_conditional():
    x, y = s.symbols("x y")
    r = s.integrate(1 / (x + y), (x, 0, 1))
    assert isinstance(r, s.Piecewise)
    assert r.args[-1].expr.has(s.Integral)


@pytest.mark.parametrize("value", [2, s.Rational(1, 3), -3, s.Rational(-3, 2)])
def test_value_outside_matches_numerics(value):
    x, y = s.symbols("x y")
    r = s.integrate(1 / (x + y), (x, 0, 1)).subs(y, value)
    assert not r.has(s.Integral)
    with mp.workdps(30):
        c = mp.mpf(str(s.N(value, 30)))
        want = mp.quad(lambda t: 1 / (t + c), [0, 1])
    assert abs(complex(s.N(r, 30)) - complex(want)) < 1e-12


def test_value_inside_stays_unevaluated():
    x, y = s.symbols("x y")
    r = s.integrate(1 / (x + y), (x, 0, 1)).subs(y, s.Rational(-1, 2))
    assert r.has(s.Integral)


@pytest.mark.parametrize("k", [0, 1, 2])
def test_reciprocal_quadratic_primitive_survives_a_merging_pole(k):
    x, a, b, n = s.symbols("x a b n", positive=True)
    j = s.Symbol("k", integer=True)
    rho = (a / b) ** (1 / n)
    f = 1 / (x**2 - 2 * rho * s.cos((1 - 2 * j) * s.pi / n) * x + rho**2)
    params = {a: 8, b: 1, n: s.Rational(3, 2), j: k}
    primitive = s.integrate(f, x).subs(params).doit()
    assert not primitive.has(s.zoo, s.nan, s.Integral)
    assert s.simplify((primitive.diff(x) - f.subs(params)).subs(x, 5)) == 0


def test_outer_integration_bounds_rule_out_a_spurious_pole_condition():
    x, y, z = s.symbols("x y z")
    f = 1 / (1 + x + y + z) ** 2
    value = s.integrate(f, (x, 0, 1), (y, 0, 1), (z, 0, 1))
    # After the three exact primitive differences the value is ln(3**9/2**14).
    assert s.simplify(value - s.log(s.Rational(19683, 16384))) == 0


def test_affine_inverse_square_over_a_reversed_box_with_negative_base():
    x, y = s.symbols("x y")
    value = s.integrate(1 / (x - 2 * y - 3) ** 2, (x, 1, 0), (y, 0, 1))
    assert s.simplify(value + s.log(s.Rational(6, 5)) / 2) == 0
