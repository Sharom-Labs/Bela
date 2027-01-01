"""A symbol is not algebraic over QQ, with or without a rational factor, and
a minimal polynomial is irreducible."""

import pytest
from sympy_bela.sympy import (
    QQ,
    I,
    Poly,
    Rational,
    apart,
    cancel,
    expand,
    factor,
    factor_list,
    minimal_polynomial,
    root,
    sqf_list,
    sqrt,
    symbols,
    to_number_field,
)
from sympy_bela.sympy.polys.polyerrors import CoercionFailed, NotAlgebraic

a, x = symbols("a x")


@pytest.mark.parametrize("coefficient", [a, 2 * a, a / 2, -3 * a])
@pytest.mark.parametrize("extension", [I, sqrt(2)])
def test_symbol_is_not_read_as_zero(coefficient, extension):
    f = x**2 + coefficient
    for call in (factor, factor_list, sqf_list, Poly):
        with pytest.raises(CoercionFailed):
            call(f, x, extension=extension)


def test_symbol_in_a_fraction_is_not_read_as_zero():
    with pytest.raises(CoercionFailed):
        cancel((x**2 / 2 + a) / x, x, extension=sqrt(2))
    with pytest.raises(CoercionFailed):
        apart((a + x / 2) / x**3, x, extension=I)


@pytest.mark.parametrize("value", [a, a / 2, 2 * a, sqrt(2) * a])
def test_symbol_is_not_algebraic_over_qq(value):
    with pytest.raises(NotAlgebraic):
        to_number_field(value, sqrt(2))
    with pytest.raises(NotAlgebraic):
        minimal_polynomial(value, x, domain=QQ)


def test_symbol_in_its_own_field_keeps_its_minimal_polynomial():
    assert expand(minimal_polynomial(a / 2, x) - (2 * x - a)) == 0


@pytest.mark.parametrize(
    "value, expected",
    [
        # c**n*Phi(x/c) for the cyclotomic polynomials Phi_10, Phi_6, Phi_12.
        (2 * root(-1, 5), x**4 - 2 * x**3 + 4 * x**2 - 8 * x + 16),
        (2 * root(-1, 3), x**2 - 2 * x + 4),
        (2 * root(-1, 6), x**4 - 4 * x**2 + 16),
        # 1 + I
        (sqrt(2) * root(-1, 4), x**2 - 2 * x + 2),
        # The square is -1 + sqrt(3)*I, a root of y**2 + 2*y + 4.
        (sqrt(2) * root(-1, 3), x**4 + 2 * x**2 + 4),
        # Irreducible by Eisenstein's criterion at 2.
        (root(2, 3) * root(-1, 3), x**3 + 2),
    ],
)
def test_root_of_minus_one_with_a_factor(value, expected):
    assert expand(minimal_polynomial(value, x) - expected) == 0


@pytest.mark.parametrize("factor_", [2, 4, -3, Rational(1, 2)])
def test_multiple_of_the_generator_is_in_the_field(factor_):
    theta = root(-1, 5)
    p = Poly(x + factor_ * theta, x, extension=theta)
    assert expand(p.as_expr() - x - factor_ * theta) == 0
