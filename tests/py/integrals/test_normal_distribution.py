"""Integrals of the normal distribution over a wedge, with Owen's T function."""

import mpmath
import pytest
from sympy_bela import owens_t
from sympy_bela.sympy import (
    I,
    Integral,
    N,
    Rational,
    S,
    cos,
    erf,
    erfi,
    exp,
    integrate,
    lambdify,
    oo,
    sin,
    sinh,
    sqrt,
    symbols,
    sympify,
)
from sympy_bela.sympy.integrals.risch import NonElementaryIntegral

x = symbols("x")
VALUES = {
    "a": Rational(1, 2), "b": Rational(-3, 4), "c": Rational(2, 3), "d": 2, "e": 1, "f": 3,
}  # fmt: skip


def quadrature(f, low, high):
    return complex(mpmath.quad(lambdify(x, f, "mpmath"), mpmath.linspace(low, high, 9)))


@pytest.mark.parametrize(
    "integrand",
    [
        "exp(a + b*x + c*x**2)/(d + e*x)",
        "exp(a - c*x**2)/(d + e*x)",
        "f**(a + b*x + c*x**2)/x",
        "sin(a + b*x + c*x**2)/(d + e*x)",
        "cos(a + b*x + c*x**2)/x",
        "cos(1/4 + x + x**2)**2/x",
        "sinh(1/4 + x + x**2)**2/x",
        "cosh(a + b*x + c*x**2)/x",
        "sinh(a + c*x**2)/(d + e*x)",
        "f**(c/(a + d*x)**2)/x**2",
        "f**(c/(a + d*x)**2)/x",
        "exp(c + d*x**2)*erf(a + b*x)",
        "exp(c - d*x**2)*erfc(a + b*x)",
        "exp(c + d*x**2)*erfi(a + b*x)",
        "exp(c + d*x**2)*x**4*erfi(a + b*x)",
        "x**2*exp(c - d*x**2)*erf(a + b*x)",
        "exp(x + d*x**2)*(1 + x)*erf(a + b*x)",
        "exp(c + d*x**2)*erf(b*x)",
        "exp(a + d*x**2)*erfc(x)",
        "exp(c - d*x**2)*erfi(b*x)",
        "cos(3*x**2/2)/(d + e*x)",
        # The square of b is the coefficient of x**2, or its negative.
        "exp(b**2*x**2)*erf(a + b*x)",
        "exp(-b**2*x**2)*erf(a + b*x)",
        "exp(-b**2*x**2)*erfi(a + b*x)",
        "exp(b**2*x**2)*erfi(a + b*x)",
    ],
)
def test_antiderivative(integrand):
    f = sympify(integrand, locals={name: symbols(name) for name in VALUES})
    primitive = integrate(f, x)
    assert primitive.has(owens_t) and not primitive.has(Integral)
    at = {symbols(name): value for name, value in VALUES.items()}
    f, primitive = f.subs(at), primitive.subs(at)
    # Between the points where the logarithms in the answer are infinite, as at
    # the mirror image of a pole: at these its imaginary part can jump.
    for low, high in [
        (Rational(2, 5), Rational(3, 5)),
        (Rational(6, 5), Rational(3, 2)),
    ]:
        found = complex(N(primitive.subs(x, high)) - N(primitive.subs(x, low)))
        expected = quadrature(f, low, high)
        assert abs(found - expected) < 1e-9 * max(1, abs(expected))


@pytest.mark.parametrize(
    "integrand",
    [
        # The linear factor vanishes where the quadratic has its extremum.
        "exp(x**2)/x",
        "exp((x + 1)**2)/(x + 1)",
        "cosh(x**2 + 4*x)/(x + 2)",
        # No constant beside x.
        "exp(-x**2)*erf(x)",
    ],
)
def test_simpler_functions_where_they_suffice(integrand):
    answer = integrate(sympify(integrand), x)
    assert not answer.has(owens_t, Integral)


@pytest.mark.parametrize(
    ("f", "low", "high"),
    [
        (exp(-(x**2)) / (x + 1), 0, 2),
        (exp(-(x**2)) / (x + 1), 0, oo),
        # Over x = 1, the mirror point of the pole.
        (exp(-(x**2)) / (x + 1), Rational(1, 2), 3),
        (exp(x**2) / (x + 1), Rational(1, 2), 3),
        (exp(x - x**2) / (x + 2), -1, 4),
        (exp(-1 / (x - 2) ** 2) / x, 1, 3),
        (sinh(x**2 - x) / (x - 3), -3, 2),
        # Not across a point, but across a cut.
        (exp(x**2) / (x + 1 + I), 0, 3),
        (exp((1 + I) * x**2) / (x + 1), 0, 3),
        (cos(x**2 + x) / (x + 1), 1, 2),
        (exp(-(x**2)) * erf(x + 1), -1, 2),
        (exp(-(x**2)) * erf(x + 1), 0, oo),
        (exp(-(x**2)) * erf(2 * x + 1), -oo, oo),
        (exp(-2 * x**2) * erf(x - 1) * x**2, -2, 3),
        (exp(x**2 / 2) * erf(x + 1), -2, 1),
        (exp(x**2) * erf(x + 1), -2, 1),
        # On the negative axis only.
        (exp(-(x**2)) * erf(x + 1), -3, -1),
        (exp(-(x**2) - 5 * x / 2) / (x - 2), Rational(-47, 10), Rational(-43, 10)),
        # Over points where the arguments of owens_t are infinite, or pass I.
        (exp(x - 2 * x**2) * erf(x + 1), -3, 2),
        (exp(2 * x - 2 * x**2) * erfi(5 * x / 2 + 1), -2, 1),
        (
            exp(-1 / (2 * (x - Rational(7, 2)) ** 2)) / x,
            Rational(34, 5),
            Rational(42, 5),
        ),
        (sin(x**2 - x / 2) / (x + 3), Rational(19, 10), Rational(41, 10)),
        (exp(x**2 / 2) * erf(x + 1) + exp(-(x**2)) * erf(x + 1), -3, 2),
    ],
)
def test_definite_integrals(f, low, high):
    value = integrate(f, (x, low, high))
    assert not value.has(Integral)
    found = complex(N(value))
    bounds = [max(low, -12), min(high, 12)]
    expected = complex(
        mpmath.quad(lambdify(x, f, "mpmath"), mpmath.linspace(*bounds, 33))
    )
    assert abs(found - expected) < 1e-9


@pytest.mark.parametrize(
    "assumptions", [{"positive": True}, {"negative": True}, {"real": True}]
)
@pytest.mark.parametrize(
    "integrand", ["exp(-x**2)*erf(x + 1)", "exp(x**2 - 4*x)/(x - 3)"]
)
def test_variable_with_assumptions(integrand, assumptions):
    v = symbols("v", **assumptions)
    primitive = integrate(sympify(integrand, locals={"x": v}), v)
    assert primitive.has(owens_t) and not primitive.has(Integral)


def test_known_value():
    # The probability that y < a + b*x for two normal variables.
    total = integrate(exp(-(x**2)) * erf(1 + 2 * x), (x, -oo, oo))
    assert not total.has(Integral)
    assert abs(N(total) - N(sqrt(S.Pi) * erf(1 / sqrt(5)))) < 1e-12


def test_there_is_still_a_proof_that_no_elementary_one_exists():
    for f in (exp(x**2) / (x + 1), exp(-(x**2)) * erf(x + 1)):
        assert isinstance(integrate(f, x, risch=True), NonElementaryIntegral)


def test_terms_that_cancel_are_gone():
    # Each of the two linear factors has an exponential integral.
    assert integrate(exp(-(x**2)) / (x**2 + 1), x) == 2 * S.Pi * S.Exp1 * owens_t(
        sqrt(2), x
    )
