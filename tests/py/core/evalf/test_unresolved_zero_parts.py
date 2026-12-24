"""Functions of a value whose exactly zero part evaluates to rounding error."""

import pytest

import sympy_bela.sympy as s

I = s.I
R = s.Rational
FOUR = (2 + I) ** 2 / (1 + I / 2) ** 2
QUARTERS = (3 + 3 * I / 2) ** 2 / (4 * (1 + I / 2) ** 2)

FUNCTIONS = {
    "exp": s.exp,
    "exp(-x)": lambda x: s.exp(-x),
    "exp(pi*x)": lambda x: s.exp(s.pi * x),
    "exp(I*x)": lambda x: s.exp(I * x),
    "exp(x + I)": lambda x: s.exp(x + I),
    "exp(x + I/8)": lambda x: s.exp(x + I / 8),
    "cosh": s.cosh,
    "sinh": s.sinh,
    "tanh": s.tanh,
    "cos": s.cos,
    "sin": s.sin,
    "tan": s.tan,
    "cos(I*x)": lambda x: s.cos(I * x),
    "2**x": lambda x: 2**x,
    "x**pi": lambda x: x**s.pi,
    "x**x": lambda x: x**x,
    "x**I": lambda x: x**I,
    "I**x": lambda x: I**x,
    "sqrt": s.sqrt,
    "cbrt": lambda x: x ** R(1, 3),
    "gamma": s.gamma,
    "log": s.log,
    "erf": s.erf,
}


@pytest.mark.parametrize("digits", [15, 30])
@pytest.mark.parametrize(
    "value, exact",
    [(QUARTERS, R(9, 4)), (FOUR, s.Integer(4)), (-QUARTERS * I, -R(9, 4) * I)],
    ids=["9/4", "4", "-9*I/4"],
)
@pytest.mark.parametrize("name", FUNCTIONS)
def test_value_keeps_its_digits(name, value, exact, digits):
    f = FUNCTIONS[name]
    got, want = s.N(f(value), digits), s.N(f(exact), digits)
    assert abs(got - want) < abs(want) * s.Float(10) ** (2 - digits)
    real, imaginary = got.as_real_imag()
    for part, other in zip((real, imaginary), want.as_real_imag()):
        if abs(other) > abs(want) / 100:
            assert part._prec > 40


def test_known_values():
    assert str(s.N(s.re(s.exp(QUARTERS)), 15)) == "9.48773583635853"
    assert str(s.N(s.exp(FOUR), 30)).startswith("54.598150033144239078110261202")
    assert abs(s.N(s.exp(FOUR)) - s.N(s.E**4)) < 1e-12
