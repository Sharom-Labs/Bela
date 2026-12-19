"""Solving affine exponentials must not depend on auxiliary polynomial degree."""

import pytest
from hypothesis import given, strategies as st

import sympy_bela.sympy as s

x = s.Symbol("x")
r = s.Symbol("r", real=True)


@pytest.mark.parametrize(
    "variable, f",
    [
        (x, 15 * s.exp(s.log(0.5) / 4 * x) - 1),  # q75652816
        (r, s.exp(-r * 14.7296138519**2) - 0.01),  # q17087629
        (r, 5 * s.exp((10**8 + 7) * r / (10**9 + 7) + 2) - 3),
    ],
)
def test_oversized_affine_exponential_returns_a_root(variable, f):
    (root,) = s.solve(f, variable)
    assert root.is_real is True
    assert abs(complex(f.subs(variable, root).evalf(40))) < 1e-12


def test_oversized_exponential_does_not_invent_a_real_root():
    h = s.exp((10**8 + 7) * r / (10**9 + 7))
    assert s.solve(h + 1, r) == []


def _residual(f, variable, root):
    # Check the stored Float values, without rounding their coefficients or
    # exponents a second time during substitution.
    exact = f.replace(lambda value: value.is_Float, s.Rational)
    return abs(complex(exact.subs(variable, s.Rational(root)).evalf(50)))


@pytest.mark.parametrize(
    "power", [0.729613851917347, -0.48937120487532, 1.21734746123913]
)
def test_oversized_affine_power_returns_float(power):
    f = (1.72961385191342 * r + 2.0147296138519) ** power - 1.27
    (root,) = s.solve(f, r)
    assert root.is_Float
    assert _residual(f, r, root) < 1e-13


@given(
    digits=st.integers(100_000_001, 900_000_007),
    negative=st.booleans(),
    power=st.booleans(),
)
def test_affine_inverse_with_many_digit_float_coefficients(digits, negative, power):
    coefficient = digits / 1_000_000_007
    if negative:
        coefficient = -coefficient
    f = (2 + r) ** coefficient - 1.25 if power else s.exp(coefficient * r) - 1.25
    (root,) = s.solve(f, r)
    assert root.is_Float
    assert _residual(f, r, root) < 1e-13


def test_oversized_power_does_not_expand_an_infinite_coefficient():
    p, t = s.symbols("p t")
    f = 1.08866210790363 * x * (1 - 0.5 * x) ** 0.5 / (0.666666666666667 - x) ** 1.5
    # q73069549's Python literal 1.99036339653399e+441 has already overflowed.
    g = (
        s.oo
        * p
        * s.exp(
            (0.724859000422363 * p + 461.638532977748 * p / t - 101419.64390802) / t
        )
    )
    with pytest.raises(
        NotImplementedError, match="No algorithms are implemented to solve equation"
    ):
        s.solve(s.Eq(f, g / t**344.113039591901), x)


def test_mixed_affine_and_hyperbolic_equation_declines_without_degree_error():
    f = 4.99472e-9 - 0.00052956 * x + 7.000486e-9 * s.sinh(62831.85307 * x - 0.62831)
    with pytest.raises(
        NotImplementedError, match="No algorithms are implemented to solve equation"
    ):
        s.solve(f, x)
