"""Where a method can't handle what it built, the next one follows."""

import pytest

import sympy_bela.sympy as s

x, a = s.symbols("x a")
HUGE = s.exp(s.exp(s.exp(5)))
ROOT = s.exp(s.Rational(3, 4))
SQUARE = s.expand(((ROOT - 1) * s.exp(x) + 2) ** 2)


@pytest.mark.parametrize(
    "integrand",
    [
        # No polynomial in log(x).
        s.exp(x / s.log(x**2 + 1)) * s.log(x) / s.log(x**2 + 1),
        # Numbers that are too large to evaluate, or not in the ring.
        s.exp(x) * s.log(HUGE * x**2 + 3 * HUGE + 1) / (HUGE * x**2 + 3 * HUGE + 1),
    ],
)
def test_open_integral_is_no_error(integrand):
    assert s.integrate(integrand, x).has(s.Integral)


def test_constant_that_joins_pieces_is_an_open_limit():
    integrand = s.log(x**2 - 9) / (x**3 * s.sqrt(x**2 - 9))
    found = s.integrate(integrand, x)
    assert not found.has(s.Integral)
    for at in (s.Rational(1, 3), s.Rational(-2, 3), s.Rational(7, 2)):
        wanted, value = (complex(e.subs(x, at).n()) for e in (integrand, found.diff(x)))
        assert abs(wanted - value) < 1e-9 * abs(wanted)


def test_error_of_a_method_is_no_error_of_integrate():
    base = (s.Symbol("w", nonzero=True) + 1) / 2
    integrand = base ** ((100 * s.Symbol("p", positive=True)) ** s.exp(x))
    assert s.integrate(integrand, x).has(s.Integral)


@pytest.mark.parametrize("options", [{}, {"risch": True}])
@pytest.mark.parametrize("numerator", [x * s.exp(x), x * s.exp(x) + 1])
def test_related_constants_are_integrated(numerator, options):
    # exp(3/2) is the square of exp(3/4), which the field doesn't know.
    integrand = numerator / SQUARE
    result = s.integrate(integrand, x, **options)
    assert not result.has(s.Integral)
    error = s.diff(result, x) - integrand
    for point in (s.Rational(1, 3), s.Rational(-7, 4)):
        assert abs(s.N(error.subs(x, point), 30)) < 1e-25


def test_infinite_integrand_is_still_an_error():
    k = s.Symbol("k", integer=True)
    with pytest.raises(s.PolynomialError):
        s.integrate(1 / (s.exp(x) + k**s.oo), x)


def test_answer_is_defined_where_the_integrand_is():
    integrand = s.log(4 - x**2) / (x**2 * s.sqrt(x**2 - 4))
    result = s.integrate(integrand, x)
    assert result.has(s.Integral) or result.subs(x, -3) is not s.nan
