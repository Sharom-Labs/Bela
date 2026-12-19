"""Lattice recombination finds the expected factors with multiplicities.

Large expected norms are irreducible: sums of distinct square roots have
2**n distinct Galois conjugates. No slow reference factorization is skipped
or used to manufacture the large expected factorization.
"""

from collections import Counter
from itertools import pairwise
from math import comb, gcd

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.polys.factortools import dup_zz_zassenhaus


def norm_poly(n):
    f = [1, 0, -2]
    for p in [3, 5, 7, 11, 13, 17][: n - 1]:
        e = [0] * len(f)
        o = e.copy()
        for i, a in enumerate(reversed(f)):
            for j in range(i + 1):
                y = i - j
                (e if y % 2 == 0 else o)[j] += a * comb(i, j) * p ** (y // 2)

        def square(a):
            out = [0] * (2 * len(a) - 1)
            for i, x in enumerate(a):
                for j, y in enumerate(a):
                    out[i + j] += x * y
            return out

        f = list(reversed([x - p * y for x, y in zip(square(e), square(o))]))
        while f[0] == 0:
            f.pop(0)
    return f


@pytest.mark.parametrize("n", [3, 4, 5])
def test_small_norms_are_irreducible(n):
    f = norm_poly(n)
    assert dup_zz_zassenhaus(f, sympy_bela.ZZ) == [f]


@pytest.mark.parametrize("n", [6, 7])
def test_large_irreducible_norms(n):
    f = norm_poly(n)
    result = dup_zz_zassenhaus(f, sympy_bela.ZZ)
    assert result == [f]
    assert repr(result) == repr([f])


def affine_shift(coefficients, scale):
    """Coefficients of f(scale*x + 1), in descending order, via Horner."""
    out = coefficients[:1]
    for coefficient in coefficients[1:]:
        out = [
            scale * out[0],
            *(a + scale * b for a, b in pairwise(out)),
            out[-1] + coefficient,
        ]
    return out


@pytest.mark.parametrize("scale", [1, 3])
def test_large_nonmonic_and_shifted_norms(scale):
    shifted = affine_shift(norm_poly(6), scale)
    content = gcd(*shifted)
    coefficients = [c // content for c in shifted]
    assert dup_zz_zassenhaus(coefficients, sympy_bela.ZZ) == [coefficients]


def test_reducible_norms_return_all_integer_factors():
    x = sympy_bela.Symbol("x")
    h = sympy_bela.Poly.from_list(norm_poly(3), x).as_expr()
    factors = [sympy_bela.Poly(h.subs(x, x + shift), x) for shift in (-1, 0, 1)]
    f = factors[0] * factors[1] * factors[2]
    actual = dup_zz_zassenhaus(f.all_coeffs(), sympy_bela.ZZ)
    assert Counter(map(tuple, actual)) == Counter(
        tuple(map(int, factor.all_coeffs())) for factor in factors
    )


def test_large_reducible_incidence_classes():
    x = sympy_bela.Symbol("x")
    h = sympy_bela.Poly.from_list(norm_poly(5), x)
    factors = [h, sympy_bela.Poly(h.as_expr().subs(x, x + 1), x)]
    f = factors[0] * factors[1]
    coefficients = list(map(int, f.all_coeffs()))
    actual = dup_zz_zassenhaus(coefficients, sympy_bela.ZZ)
    # Each norm is irreducible and the shifted root sets are disjoint.
    expected = [tuple(map(int, g.all_coeffs())) for g in factors]
    assert Counter(map(tuple, actual)) == Counter(expected)
    for domain in ["ZZ", "QQ"]:
        rf = sympy_bela.Poly.from_list(coefficients, x, domain=domain)
        content, factors = rf.factor_list()
        assert content == 1
        assert Counter((tuple(g.all_coeffs()), n) for g, n in factors) == Counter(
            (g, 1) for g in expected
        )


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("multiplicity", [1, 2])
def test_public_factor_list_content_multiplicities_and_printed_form(
    domain, multiplicity
):
    coefficients = norm_poly(6)
    x = sympy_bela.Symbol("x")
    f = sympy_bela.Poly.from_list(coefficients, x, domain=domain)
    actual = (-6 * f**multiplicity).factor_list()
    sx = sympy.Symbol("x")
    sf = sympy.Poly.from_list(coefficients, sx, domain=domain)
    expected = (sympy.Integer(-6), [(sf, multiplicity)])
    assert str(actual) == str(expected)
    assert repr(actual) == repr(expected)
    assert sympy_bela.srepr(actual) == sympy.srepr(expected)
