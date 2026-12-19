"""extension=sqrt(-d): a term's symbol-free part (sqrt(d)*I) is one
coefficient of QQ<sqrt(-d)>, never the two generators I and sqrt(d)
(T0452). Verified by multiplying back, not against SymPy, which has the
bug."""

import pytest
from sympy_bela.sympy import I, Poly, Symbol, cancel, expand, factor_list, gcd, sqrt

x = Symbol("x")
DS = [-2, -3, -5, -6, -7, -11, -15, -23]


def _cases(a):
    # Second factors whose constant term holds the generator.
    return [x + 1 + a, x - 1 - a, x + 2 * a + 3]


@pytest.mark.parametrize("d", DS)
def test_factor_list(d):
    a = sqrt(d)
    for other in _cases(a):
        f = expand((x - a) * other)
        assert Poly(f, extension=a).gens == (x,)
        c, fs = factor_list(f, extension=a)
        prod = c
        for g, m in fs:
            assert Poly(g, x).degree() == 1
            prod = prod * g**m
        assert expand(prod - f) == 0
        assert sum(m for _, m in fs) == 2


@pytest.mark.parametrize("d", DS)
def test_gcd_divides_both(d):
    a = sqrt(d)
    for other in _cases(a):
        f1 = expand((x - a) * other)
        f2 = expand((x - a) * (x + a))
        g = gcd(f1, f2, extension=a)
        assert Poly(g, x).degree() == 1
        assert expand(g.subs(x, a)) == 0
        for f in (f1, f2):
            assert Poly(f, x, extension=a).rem(Poly(g, x, extension=a)).is_zero


@pytest.mark.parametrize("d", DS)
def test_cancel(d):
    a = sqrt(d)
    for other in _cases(a):
        f = expand((x - a) * other)
        r = cancel(f / (x - a), extension=a)
        assert expand(r - other) == 0


@pytest.mark.slow
def test_gaussian_factorization_of_a_large_integral_product():
    y, z = Symbol("y"), Symbol("z")
    f = expand(
        (x**2 * y - 3 * y**3 * z - 1)
        * (
            755540955596 * x**3 * y**3
            + 204167627729 * x**2 * z**2
            + 294474597052 * y**3
        )
        * (x**2 + 1)
        * x
        * z**2
    )
    c, factors = factor_list(f, extension=I)
    result = c
    for g, multiplicity in factors:
        result *= g**multiplicity
    assert expand(result - f) == 0
    assert (x - I, 1) in factors and (x + I, 1) in factors
    assert (z, 2) in factors
