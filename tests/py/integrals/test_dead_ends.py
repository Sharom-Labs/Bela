"""`integrate` when one of its methods fails inside: the next method runs."""

import pytest
from sympy_bela.sympy import Integral, Rational, Symbol, integrate, oo, symbols

a, b, c, d, x = symbols("a b c d x")


def test_a_method_that_rejects_its_own_parameters_is_skipped():
    # Raised "ValueError: Non-suitable parameters."
    f = (a + b * x + c * x**2 + d * x**3) / ((1 + x) ** 3 * (1 + 2 * x) ** 2.5)
    result = integrate(f, x)
    assert result.has(Integral) or abs(
        (result.diff(x) - f).subs({a: 1, b: 2, c: 3, d: 5, x: Rational(1, 3)}).evalf()
    ) < 1e-6


@pytest.mark.parametrize("options", [{}, {"meijerg": True}, {"risch": False}])
def test_decimal_powers_raise_no_internal_error(options):
    # Raised "expr not of form a*x**b" or a PolynomialError.
    f = (a + b * x) / ((1 + x) ** 3 * (1 + 2 * x) ** 2.5)
    assert integrate(f, x, **options).free_symbols >= {a, b, x}


def test_an_integrand_with_an_infinity_is_an_error():
    with pytest.raises(ValueError, match="must be finite"):
        integrate(x / (x - oo), x)
    with pytest.raises(ValueError, match="must be finite"):
        integrate(1 / (x**2 - oo), x)


def test_an_unsolvable_integral_with_parameters_stays_unevaluated():
    n = Symbol("n")
    f = 1 / (a + b * x**n) ** Rational(5, 2)
    assert integrate(f, x).free_symbols >= {a, b, n, x}
