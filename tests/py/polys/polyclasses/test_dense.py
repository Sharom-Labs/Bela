"""The dense polynomial functions (densebasic, densearith, densetools,
euclidtools, sqfreetools, factortools, galoistools) against SymPy, on
random polynomials."""

import random
from fractions import Fraction

import pytest
import sympy.polys.densearith as s_da
import sympy.polys.densebasic as s_db
import sympy.polys.densetools as s_dt
import sympy.polys.euclidtools as s_eu
import sympy.polys.factortools as s_ft
import sympy.polys.galoistools as s_gf
import sympy.polys.sqfreetools as s_sq
import sympy_bela.sympy.polys.densearith as r_da
import sympy_bela.sympy.polys.densebasic as r_db
import sympy_bela.sympy.polys.densetools as r_dt
import sympy_bela.sympy.polys.euclidtools as r_eu
import sympy_bela.sympy.polys.factortools as r_ft
import sympy_bela.sympy.polys.galoistools as r_gf
import sympy_bela.sympy.polys.sqfreetools as r_sq
from sympy import QQ as S_QQ
from sympy import ZZ as S_ZZ
from sympy_bela.sympy.polys import QQ as R_QQ
from sympy_bela.sympy.polys import ZZ as R_ZZ


def plain(x):
    """A result with the coefficients as ints and Fractions."""
    if isinstance(x, (list, tuple)):
        return type(x)(plain(i) for i in x)
    if isinstance(x, dict):
        return {plain(k): plain(v) for k, v in x.items()}
    if not isinstance(x, int) and hasattr(x, "numerator"):
        return Fraction(int(x.numerator), int(x.denominator))
    return x


def rand_dmp(rng, u, n):
    """A random polynomial in ``u + 1`` variables with integer
    coefficients."""
    if u == 0:
        f = [rng.randint(-9, 9) for _ in range(rng.randint(0, n) + 1)]
    else:
        f = [rand_dmp(rng, u - 1, n) for _ in range(rng.randint(0, n) + 1)]
    return s_db.dmp_strip(f, u)


def coeffs(f, K):
    """``f``'s integer coefficients as elements of ``K``, the odd ones over
    3 in a field."""
    if isinstance(f, list):
        return [coeffs(c, K) for c in f]
    if K in (S_QQ, R_QQ):
        return K(f, 3) if f % 2 else K(f)
    return K(f)


def run(mod, name, args, u, K):
    try:
        return ("ok", plain(getattr(mod, name)(*args, u, K)))
    except Exception as e:  # noqa: BLE001
        return ("err", type(e).__name__)


UNARY = [
    (s_da, r_da, "dmp_neg"),
    (s_da, r_da, "dmp_abs"),
    (s_da, r_da, "dmp_sqr"),
    (s_da, r_da, "dmp_max_norm"),
    (s_da, r_da, "dmp_l1_norm"),
    (s_dt, r_dt, "dmp_ground_content"),
    (s_dt, r_dt, "dmp_ground_primitive"),
    (s_dt, r_dt, "dmp_ground_monic"),
    (s_sq, r_sq, "dmp_sqf_part"),
    (s_sq, r_sq, "dmp_sqf_list"),
    (s_sq, r_sq, "dmp_sqf_p"),
    (s_ft, r_ft, "dmp_factor_list"),
]

BINARY = [
    (s_da, r_da, "dmp_add"),
    (s_da, r_da, "dmp_sub"),
    (s_da, r_da, "dmp_mul"),
    (s_da, r_da, "dmp_div"),
    (s_da, r_da, "dmp_pdiv"),
    (s_da, r_da, "dmp_prem"),
    (s_eu, r_eu, "dmp_gcd"),
    (s_eu, r_eu, "dmp_lcm"),
    (s_eu, r_eu, "dmp_inner_gcd"),
    (s_eu, r_eu, "dmp_resultant"),
    (s_eu, r_eu, "dmp_cancel"),
    (s_dt, r_dt, "dmp_compose"),
]


@pytest.mark.parametrize("seed", range(6))
@pytest.mark.parametrize("u", [0, 1, 2])
@pytest.mark.parametrize("field", [False, True])
def test_dmp_random(seed, u, field):
    rng = random.Random(1000 * u + seed)
    s_k, r_k = (S_QQ, R_QQ) if field else (S_ZZ, R_ZZ)
    f, g = rand_dmp(rng, u, 3), rand_dmp(rng, u, 3)
    sf, sg = coeffs(f, s_k), coeffs(g, s_k)
    rf, rg = coeffs(f, r_k), coeffs(g, r_k)
    for s_mod, r_mod, name in UNARY:
        assert run(r_mod, name, (rf,), u, r_k) == run(s_mod, name, (sf,), u, s_k), name
    for s_mod, r_mod, name in BINARY:
        r = run(r_mod, name, (rf, rg), u, r_k)
        if (
            name == "dmp_resultant"
            and len(sf) < len(sg)
            and len(sf) % 2 == len(sg) % 2 == 0
        ):
            # Use the nonswapping PRS and restore the odd row-block sign.
            ordered = s_mod.dmp_resultant(sg, sf, u, s_k)
            ordered = s_da.dmp_neg(ordered, u - 1, s_k) if u else -ordered
            expected = ("ok", plain(ordered))
        else:
            expected = run(s_mod, name, (sf, sg), u, s_k)
        assert r == expected, name


@pytest.mark.parametrize("seed", range(10))
def test_densebasic_random(seed):
    rng = random.Random(seed)
    for u in (0, 1, 2):
        f = rand_dmp(rng, u, 3)
        for name in ("dmp_degree", "dmp_degree_list", "dmp_strip", "dmp_zero_p"):
            assert plain(getattr(r_db, name)(f, u)) == plain(getattr(s_db, name)(f, u))
        for name in ("dmp_to_dict", "dmp_terms_gcd", "dmp_deflate", "dmp_exclude"):
            r = getattr(r_db, name)(f, u, R_ZZ)
            assert plain(r) == plain(getattr(s_db, name)(f, u, S_ZZ)), name
        d = s_db.dmp_to_dict(f, u)
        assert plain(r_db.dmp_from_dict(d, u, R_ZZ)) == plain(
            s_db.dmp_from_dict(d, u, S_ZZ)
        )


@pytest.mark.parametrize("p", [2, 3, 5, 7, 11])
def test_galois_random(p):
    rng = random.Random(p)
    for _ in range(5):
        f = s_gf.gf_strip([rng.randint(0, p - 1) for _ in range(rng.randint(1, 7))])
        g = s_gf.gf_strip([rng.randint(0, p - 1) for _ in range(rng.randint(1, 5))])
        if f:
            for name in (
                "gf_sqf_list",
                "gf_factor",
                "gf_sqf_part",
                "gf_irreducible_p",
                "gf_monic",
            ):
                r = getattr(r_gf, name)(f, p, R_ZZ)
                assert plain(r) == plain(getattr(s_gf, name)(f, p, S_ZZ)), name
        for name in (
            "gf_add",
            "gf_sub",
            "gf_mul",
            "gf_gcd",
            "gf_lcm",
            "gf_cofactors",
            "gf_gcdex",
        ):
            r = getattr(r_gf, name)(f, g, p, R_ZZ)
            assert plain(r) == plain(getattr(s_gf, name)(f, g, p, S_ZZ)), name
        if g:
            assert plain(r_gf.gf_div(f, g, p, R_ZZ)) == plain(
                s_gf.gf_div(f, g, p, S_ZZ)
            )
