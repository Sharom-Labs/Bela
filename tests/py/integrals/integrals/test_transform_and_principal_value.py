"""`Integral.transform` and `Integral.principal_value`."""

import pytest
import sympy_bela.sympy as s

x, y = s.symbols("x y")


@pytest.mark.parametrize(
    ("integral", "change"),
    [
        (s.Integral(1 / (1 + x**2), (x, -1, 1)), (1 / x, y)),
        (s.Integral(1 / (1 + x**2), (x, -1, 1)), (x, 1 / y)),
        (s.Integral(1 / (1 + x**2), (x, 0, 3)), (1 / (x - 1), y)),
        (s.Integral(s.exp(-(x**2)), (x, -s.oo, s.oo)), (x, 1 / y)),
    ],
)
def test_no_transform_with_a_pole_between_the_limits(integral, change):
    with pytest.raises(ValueError):
        integral.transform(*change)


@pytest.mark.parametrize(
    ("integral", "change"),
    [
        (s.Integral(x**2, (x, 0, 1)), (x, -y)),
        (s.Integral(x**2, (x, 0, 1)), (x, -2 * y)),
        (s.Integral(x**2, (x, 0, 1)), (x, 1 - y)),
        (s.Integral(1 / (1 + x**2), (x, 1, 3)), (x, 1 / y)),
        (s.Integral(1 / (1 + x**2), (x, 0, 3)), (1 / (x + 1), y)),
    ],
)
def test_transform_keeps_the_value(integral, change):
    value = integral.transform(*change).doit()
    assert abs(s.N(value - integral.doit())) < 1e-12


@pytest.mark.parametrize(
    ("integral", "value"),
    [
        (s.Integral(s.tan(x), (x, 0, 3)), -s.log(-s.cos(3))),
        (
            s.Integral(1 / s.sin(x), (x, -1, 2)),
            s.log(s.tan(1)) - s.log(s.tan(s.Rational(1, 2))),
        ),
        (s.Integral(1 / x, (x, -1, 2)), s.log(2)),
        # Without a pole, but with a jump of the antiderivative at pi.
        (s.Integral(1 / (2 + s.cos(x)), (x, 0, 2 * s.pi)), 2 * s.sqrt(3) * s.pi / 3),
        (s.Integral(1 / (5 - 4 * s.cos(x)), (x, 0, 2 * s.pi)), 2 * s.pi / 3),
        (s.Integral(x, (x, -s.oo, s.oo)), 0),
        # A pole at 0 and a jump of the antiderivative at pi.
        (
            s.Integral(1 / x + 1 / (2 + s.cos(x)), (x, -1, 2 * s.pi)),
            s.log(2 * s.pi)
            + 2 * s.sqrt(3) * s.pi / 3
            + 2 * s.sqrt(3) * s.atan(s.tan(s.Rational(1, 2)) / s.sqrt(3)) / 3,
        ),
        # A pole and a jump of the integrand.
        (s.Integral(1 / x + s.sign(x - s.Rational(1, 2)), (x, -1, 1)), -1),
        (s.Integral(1 / x + s.floor(x), (x, -1, 2)), s.log(2)),
    ],
)
def test_principal_value(integral, value):
    assert abs(s.N(integral.principal_value() - value)) < 1e-12


@pytest.mark.parametrize("at", [1, 3])
def test_principal_value_with_a_parameter_and_a_jump(at):
    # The integral of 1/(2 + cos(x)) over a period is 2*pi/sqrt(3).
    a = s.Symbol("a", positive=True)
    part = 2 * s.pi / s.sqrt(3) + 2 * s.atan(s.tan(s.Rational(1, 2)) / s.sqrt(3)) / s.sqrt(3)
    pole = s.log(2 * s.pi)
    for f, expected in [
        (1 / x + a / (2 + s.cos(x)), pole + at * part),
        (a / x + 1 / (2 + s.cos(x)), at * pole + part),
    ]:
        value = s.Integral(f, (x, -1, 2 * s.pi)).principal_value()
        assert not value.has(s.Integral)
        assert abs(s.N(value.subs(a, at) - expected)) < 1e-12
