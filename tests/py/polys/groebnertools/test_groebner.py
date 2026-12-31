"""Groebner bases (``groebnertools``, ``polytools.groebner``) against
SymPy, on random ideals."""

import random

import pytest
import sympy
import sympy.polys.groebnertools as s_gt
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.polys.groebnertools as r_gt
from sympy.polys.rings import ring as s_ring
from sympy_bela.sympy.polys.rings import ring as r_ring


def rand_poly(rng, gens, terms=3, deg=2):
    p = 0
    for _ in range(terms):
        t = rng.randint(-3, 3)
        for g in gens:
            t *= g ** rng.randint(0, deg)
        p += t
    return p


@pytest.mark.parametrize("seed", range(6))
@pytest.mark.parametrize("order", ["lex", "grlex", "grevlex"])
@pytest.mark.parametrize("method", ["buchberger", "f5b"])
def test_groebner_random(seed, order, method):
    rng = random.Random(seed)
    sx, rx = sympy.symbols("x y z"), sympy_bela.symbols("x y z")
    exps = [
        [(rng.randint(-3, 3), [rng.randint(0, 2) for _ in range(3)]) for _ in range(3)]
        for _ in range(2)
    ]

    def build(gens):
        return [
            sum(c * gens[0] ** a * gens[1] ** b * gens[2] ** e for c, (a, b, e) in p)
            for p in exps
        ]

    s = sympy.groebner(build(sx), *sx, order=order, method=method)
    r = sympy_bela.groebner(build(rx), *rx, order=order, method=method)
    assert [str(e) for e in r.exprs] == [str(e) for e in s.exprs]
    assert r.is_zero_dimensional == s.is_zero_dimensional


@pytest.mark.parametrize("seed", range(4))
def test_ring_groebner(seed):
    rng = random.Random(seed)
    SR, *sg = s_ring("x,y", sympy.QQ, "grlex")
    RR, *rg = r_ring("x,y", sympy_bela.polys.QQ, "grlex")
    exps = [
        [(rng.randint(-3, 3), rng.randint(0, 3), rng.randint(0, 3)) for _ in range(3)]
        for _ in range(2)
    ]
    sf = [sum(c * sg[0] ** a * sg[1] ** b for c, a, b in p) for p in exps]
    rf = [sum(c * rg[0] ** a * rg[1] ** b for c, a, b in p) for p in exps]
    sb = s_gt.groebner(sf, SR)
    rb = r_gt.groebner(rf, RR)
    assert [str(p) for p in rb] == [str(p) for p in sb]
    assert r_gt.is_groebner(rb, RR) == s_gt.is_groebner(sb, SR)
    assert r_gt.is_reduced(rb, RR) == s_gt.is_reduced(sb, SR)
    if len(rf) == 2 and all(rf):
        assert str(r_gt.groebner_lcm(rf[0], rf[1])) == str(
            s_gt.groebner_lcm(sf[0], sf[1])
        )


@pytest.mark.parametrize("method", ["buchberger", "f5b"])
def test_zero_polynomials_do_not_change_the_generated_ideal(method):
    ring, x, _ = r_ring("x,y", sympy_bela.QQ)
    assert r_gt.groebner([ring.zero, x, ring.zero], ring, method=method) == [x]
    assert r_gt.groebner([ring.zero], ring, method=method) == []


def test_the_expressions_of_a_basis_are_built_once():
    from time import process_time

    x = sympy_bela.symbols("x0:7")

    def at(i):
        return x[abs(i)] if abs(i) < 7 else 0

    span = range(-6, 7)
    katsura = [sum(at(i) for i in span) - 1]
    katsura += [sum(at(i) * at(m - i) for i in span) - x[m] for m in range(6)]
    basis = sympy_bela.groebner(katsura, *x, order="grevlex")
    basis = sympy_bela.groebner(list(basis.exprs), *x, order="grevlex")
    start = process_time()
    first = basis.exprs
    once = process_time() - start
    start = process_time()
    again = [basis.exprs for _ in range(100)]
    assert process_time() - start < 20 * once + 0.01
    assert all(found == first for found in again)
    assert [basis[i] for i in range(len(basis))] == list(basis) == first
    # The list is the caller's own.
    first.clear()
    assert basis.exprs == again[0]
