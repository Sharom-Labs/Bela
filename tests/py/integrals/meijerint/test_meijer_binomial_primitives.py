"""Generic symbolic binomial powers retain the strict hypergeometric form."""

import sys

import pytest
import sympy_bela.sympy as s
from integral_answers import assert_same_or_as_good
from sympy_bela.sympy.integrals.meijerint import meijerint_indefinite

from just.benchmarks.speed_counters import delta, reader, stamp

x, z, a, b, p = s.symbols("x z a b p")


@pytest.mark.parametrize(
    "integrand, variable, expected",
    [
        # FriCAS bugs2007.input:54 and :48; stored SymPy 1.14 results.
        (
            x**a * (1 + x**b) ** p,
            x,
            (
                "x**(a + 1)*gamma(a/b + 1/b)*hyper((-p, a/b + 1/b), (a/b + 1 + 1/b,), "
                "x**b*exp_polar(I*pi))/(b*gamma(a/b + 1 + 1/b))"
            ),
        ),
        (
            (1 + z**a) ** b,
            z,
            "z*gamma(1/a)*hyper((1/a, -b), (1 + 1/a,), z**a*exp_polar(I*pi))/(a*gamma(1 + 1/a))",
        ),
    ],
)
def test_symbolic_binomial_primitive_preserves_strict_output_and_avoids_probes(
    integrand, variable, expected
):
    read = reader()
    start = stamp(read)
    value = meijerint_indefinite(integrand, variable)
    work = delta(start, read)["instructions"]
    assert str(value) == expected
    assert_same_or_as_good(
        integrand, variable, s.integrate(integrand, variable), expected
    )
    if sys.platform == "darwin":
        # The verified identity is cheap; the old numerical probes used
        # over three billion instructions even on the smaller case.
        assert work < 1_000_000_000


@pytest.mark.slow  # The generic search checks complex branches before declining.
@pytest.mark.parametrize("exponent", [s.S.Half, -s.Rational(1, 4)])
def test_binomial_primitive_preserves_principal_power_and_zero_coefficient(exponent):
    # The positive-parameter Meijer answer is not valid for negative a.
    # Keeping the original principal power supplies the correct phase.
    integrand = (a + b * x**4) ** exponent
    primitive = s.integrate(integrand, x)
    assert not primitive.has(s.Integral)
    above = 1 + s.I / 5
    below = 1 - s.I / 5
    for av, bv, point in [
        (2, 1, above),
        (-2, 1, above),
        (-2, 1, below),
        (-2, 1, 2),
        (0, -2, above),
    ]:
        parameters = {a: av, b: bv}
        # Specialize before differentiating to check the a = 0 fiber too.
        derivative = primitive.subs(parameters).diff(x)
        residual = (derivative - integrand.subs(parameters)).evalf(35, subs={x: point})
        assert abs(complex(residual)) < 1e-25


@pytest.mark.slow  # Run the default search before testing the rational recovery.
@pytest.mark.parametrize("weight", [-1, -4])
def test_resonant_binomial_primitive_has_the_right_derivative(weight):
    integrand = x**weight / (a + b * x**3) ** s.Rational(2, 3)
    primitive = s.integrate(integrand, x)
    assert not primitive.has(s.Integral)
    # The two weights exercise rho = 0 and rho = -1; at a = 0 or b = 0
    # the surviving monomial must be integrated without the substitution.
    for av, bv, point in [
        (-2, 1, 1 + s.I / 5),
        (-2, 1, 1 - s.I / 5),
        (0, -2, 2),
        (2, 0, 2),
    ]:
        parameters = {a: av, b: bv}
        residual = (
            primitive.subs(parameters).diff(x) - integrand.subs(parameters)
        ).evalf(35, subs={x: point})
        assert abs(complex(residual)) < 1e-25
