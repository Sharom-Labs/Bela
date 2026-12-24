"""Values that are equal have one representation."""

import pytest
from sympy_bela.sympy import (
    GF,
    QQ,
    ZZ,
    I,
    Poly,
    Rational,
    field,
    groebner,
    ring,
    sqrt,
    symbols,
)

x, y, z = symbols("x y z")


def test_square_in_characteristic_two():
    p = Poly(x * y + x + z**2, x, y, z, modulus=2)
    again = Poly((p * p).as_expr(), x, y, z, modulus=2)
    assert p * p == p**2 == again
    assert hash(p * p) == hash(again)
    assert (p * 2).is_zero and p * 2 == Poly(0, x, y, z, modulus=2)


@pytest.mark.parametrize("p", [2, 3, 5])
def test_derivative_in_characteristic_p(p):
    _, X, Y = ring("X,Y", GF(p))
    f = X**p + 1
    assert f.diff(X) == 0 and not f.diff(X)
    assert (X ** (p + 1) + Y).diff(X) == X**p


@pytest.mark.parametrize(
    "domain",
    [GF(7), QQ.algebraic_field(I), QQ.algebraic_field(sqrt(2)), QQ, ZZ],
)
def test_fractions(domain):
    _, A, B = field("A,B", domain)
    f, g = (2 * A) / (2 * B), A / B
    assert f == g and hash(f) == hash(g)
    f, g = (3 * A + 1) / (2 * B + 1), (6 * A + 2) / (4 * B + 2)
    assert f == g and hash(f) == hash(g) and f - g == 0
    assert (f * g) / g == f and f**2 / f == f


def test_sign_of_algebraic_numbers():
    K = QQ.algebraic_field(sqrt(2))
    for a, sign in ((2 - sqrt(2), 1), (1 - sqrt(2), -1), (sqrt(2) - 2, -1), (sqrt(2), 1)):
        a = K.from_sympy(a)
        assert K.is_negative(a) is (sign < 0) and K.is_positive(a) is (sign > 0)
        assert K.is_nonnegative(a) is (sign > 0) and K.is_nonpositive(a) is (sign < 0)
    assert not K.is_negative(K.zero) and not K.is_positive(K.zero)
    assert K.is_nonnegative(K.zero) and K.is_nonpositive(K.zero)


def test_contains_with_rational_coefficients():
    G = groebner([5 * y + 7, -2 * x - 4 * y - 5], x, y)
    assert G.contains(x / 2) is False
    assert G.contains(y / 3 + Rational(7, 15)) is True
    assert G.contains(5 * y + 7) is True
