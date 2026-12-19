"""Resultants and their PRS: argument order and sign, with exact witnesses."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.polys import euclidtools as eu


@pytest.mark.parametrize("domain", ["ZZ", "QQ", "GF(7)", "QQ<sqrt(2)>"])
@pytest.mark.parametrize("multivariate", [False, True])
@pytest.mark.parametrize("prs", [False, True])
def test_ordered_resultant(domain, multivariate, prs):
    x, y = s.symbols("x y")
    z = y if multivariate else 1
    gens = (x, y) if multivariate else (x,)
    f = s.Poly(x, *gens, domain=domain)
    g = s.Poly(x**3 + z, *gens, domain=domain)
    value = f.resultant(g, includePRS=prs)
    if prs:
        value, sequence = value
        assert sequence == [g, f, s.Poly(-z, *gens, domain=domain)]
    assert value == (s.Poly(z, y, domain=domain) if multivariate else 1)


@pytest.mark.parametrize("common_root", [False, True])
def test_dense_integer_resultant_keeps_sign_after_bad_prime(common_root):
    x = s.Symbol("x")
    p = 2**31 - 1
    f = s.Poly((x + 2) ** 35, x)
    # The leading coefficient vanishes in the first modular image. The
    # resultant of the monic f is g(-2)**35, even with a repeated root.
    expr = p * (x + 1) ** 33
    g = s.Poly(expr + (p if common_root else 3), x)
    expected = 0 if common_root else (3 - p) ** 35
    assert f.resultant(g) == expected
    assert g.resultant(f) == -expected  # both degrees are odd
    assert f.resultant(g, includePRS=True)[0] == expected


@pytest.mark.parametrize("u", [0, 1])
def test_dense_resultant_order_and_prs(u):
    # res(x, x**3 + 1) = 1. SymPy 1.14 returns the wrong sign (-1) here.
    if u == 0:
        f, g, expected, last = [1, 0], [1, 0, 0, 1], 1, [-1]
    else:
        f, g, expected, last = [[1], []], [[1], [], [], [1, 0]], [1, 0], [[-1, 0]]
    assert eu.dmp_resultant(f, g, u, s.ZZ) == expected
    # Converting the PRS scalar must leave the actual PRS unchanged.
    assert eu.dmp_prs_resultant(f, g, u, s.ZZ) == (expected, [g, f, last])
    if u == 0:
        assert eu.dup_resultant(f, g, s.ZZ) == expected
        assert eu.dup_prs_resultant(f, g, s.ZZ) == (expected, [g, f, last])
