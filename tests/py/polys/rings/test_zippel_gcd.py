"""Adaptive sparse gcds retain canonical factors, cofactors and parent identity."""

import importlib
import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def sparse_case(lib, variables, degree, terms, seed, domain):
    ring = importlib.import_module(f"{lib.__name__}.polys.rings").ring
    parent, *_ = ring(",".join(f"x{i}" for i in range(variables)), getattr(lib, domain))
    rng = random.Random(seed)

    def sparse():
        values = {}
        for _ in range(terms):
            coefficient = rng.randrange(-1000, 1001) or 1
            monomial = tuple(rng.randrange(degree + 1) for _ in range(variables))
            values[monomial] = values.get(monomial, 0) + coefficient
        values[(0,) * variables] = 1
        return parent.from_dict(values)

    h, a = sparse(), sparse()
    return parent, h, a, a + 1


def packet(polynomials):
    return [
        (str(p), repr(p), sorted((m, str(c)) for m, c in p.items()))
        for p in polynomials
    ]


@pytest.mark.parametrize("variables", [2, 3, 4, 5])
@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("seed", [1, 7])
def test_exact_installed_reference_cofactors(variables, domain, seed):
    results = []
    for lib in (sympy, sympy_bela):
        parent, h, a, b = sparse_case(lib, variables, 2, 3, seed, domain)
        f, g = -6 * h * a, 15 * h * b
        got = f.cofactors(g)
        assert all(p.ring is parent for p in got)
        assert got[0] * got[1] == f
        assert got[0] * got[2] == g
        assert got[0] == f.gcd(g)
        results.append(packet(got))
    assert results[0] == results[1]


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
def test_adaptive_sparse_dispatch_matches_the_installed_gcd(domain):
    results = []
    for lib in (sympy, sympy_bela):
        parent, h, a, b = sparse_case(lib, 5, 3, 5, 23, domain)
        f, g = h * a, h * b
        got = f.cofactors(g)
        assert all(p.ring is parent for p in got)
        results.append(packet(got))
    assert results[0] == results[1]


@pytest.mark.parametrize("variables", [5, 8, 12, 16])
@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("seed", [1, 11])
def test_wide_sparse_certificates_against_exact_reference_factors(
    variables, domain, seed
):
    # A and A+1 are coprime in every characteristic. Thus these expectations
    # are exact without asking the reference's dense heuristic to build a
    # 7**16 coefficient box just to rediscover the known common factor.
    results = []
    for lib in (sympy, sympy_bela):
        parent, h, a, b = sparse_case(lib, variables, 3, 6, seed, domain)
        f, g = -6 * h * a, 15 * h * b
        if domain == "QQ":
            expected = (h.monic(), -6 * h.LC * a, 15 * h.LC * b)
        else:
            unit = -1 if h.LC < 0 else 1
            expected = (3 * unit * h, -2 * unit * a, 5 * unit * b)
        if lib is sympy_bela:
            got = f.cofactors(g)
            assert got == expected
            assert all(p.ring is parent for p in got)
            assert got[0] * got[1] == f
            assert got[0] * got[2] == g
            assert f.gcd(g) == got[0]
            reduced = (-2 * a, 5 * b)
            if reduced[1].LC < 0:
                reduced = tuple(-p for p in reduced)
            assert f.cancel(g) == reduced
            results.append(packet(got))
        else:
            results.append(packet(expected))
    assert results[0] == results[1]


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
def test_common_monomials_and_nonconstant_coefficient_contents(domain):
    results = []
    for lib in (sympy, sympy_bela):
        ring = importlib.import_module(f"{lib.__name__}.polys.rings").ring
        parent, x, y, z, t = ring("x,y,z,t", getattr(lib, domain))
        h = (y + z) * (x**2 * t + (2**90 + 1) * y + 1)
        a = x + z**2 + t
        f, g = -6 * y**3 * t * h * a, 15 * y**2 * t**4 * h * (a + 1)
        got = f.cofactors(g)
        assert got[0] * got[1] == f
        assert got[0] * got[2] == g
        assert all(p.ring is parent for p in got)
        results.append(packet(got))
    assert results[0] == results[1]


@pytest.mark.parametrize("variables", [8, 12])
def test_sparse_rational_denominators_keep_monic_normalization(variables):
    results = []
    for lib in (sympy, sympy_bela):
        parent, h, a, _ = sparse_case(lib, variables, 3, 6, 91, "QQ")
        h = h * lib.QQ(1, 7)
        a = a * lib.QQ(2, 3)
        b = a + lib.QQ(1, 5)
        f, g = lib.QQ(-6, 11) * h * a, lib.QQ(15, 13) * h * b
        expected = (h.monic(), lib.QQ(-6, 11) * h.LC * a, lib.QQ(15, 13) * h.LC * b)
        got = f.cofactors(g) if lib is sympy_bela else expected
        assert got == expected
        assert all(p.ring is parent for p in got)
        assert got[0] * got[1] == f
        assert got[0] * got[2] == g
        results.append(packet(got))
    assert results[0] == results[1]
