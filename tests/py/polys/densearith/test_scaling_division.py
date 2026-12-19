"""Long division and trial division at sizes where the remainder update
dominates (in-place `dup_rr_div`/`dup_ff_div`), against SymPy.

The random cases are a fixed-seed fuzz of the division paths: ring and
field domains, exact and failing divisions, divisors of every degree.
"""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from sympy_bela.sympy import QQ, ZZ
from sympy_bela.sympy.polys.densearith import dup_ff_div, dup_mul_term, dup_rr_div


def _poly(rng, deg, lo=-9, hi=9, frac=False):
    terms = []
    for k in range(deg, -1, -1):
        c = rng.randint(lo, hi)
        if k == deg and c == 0:
            c = 1
        if frac and rng.random() < 0.3:
            c = f"Rational({c}, {rng.randint(1, 5)})"
        terms.append(f"({c})*x**{k}")
    return " + ".join(terms)


def _cases():
    rng = random.Random(20261031)
    cases = [f"factor(x**{n} - 1)" for n in (12, 30, 60, 105, 210, 360)]
    cases += [
        "factor(x**120 + 1)",
        "factor_list(x**90 - 1)",
        "factor(expand((x**6 - 1)**3*(x**10 + x**5 + 1)))",
        "sqf_list(expand((x**30 - 1)**2*(x**7 + 3)))",
    ]
    for _ in range(40):
        df, dg = rng.randint(0, 40), rng.randint(0, 12)
        f, g = _poly(rng, df), _poly(rng, dg, lo=-3, hi=3)
        dom = rng.choice(["ZZ", "QQ", "GF(7)"])
        if dom == "GF(7)":
            cases.append(f"Poly({f}, x, modulus=7).div(Poly({g}, x, modulus=7))")
        else:
            cases.append(f"div({f}, {g}, x, domain={dom})")
            cases.append(f"Poly({f}, x, domain={dom}).rem(Poly({g}, x, domain={dom}))")
    for _ in range(25):
        # Exact divisions, with monic and non-monic divisors.
        dq, dg = rng.randint(0, 25), rng.randint(1, 8)
        q, g = _poly(rng, dq, frac=True), _poly(rng, dg, lo=-4, hi=4)
        cases.append(f"div(expand(({q})*({g})), {g}, x)")
        cases.append(f"Poly(expand(({q})*({g})), x).exquo(Poly({g}, x))")
    return cases


CASES = _cases()


def run(M, c):
    ns = public(M)
    ns["x"], ns["y"] = M.symbols("x y")
    try:
        return M.srepr(eval(c, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("divide,domain", [(dup_rr_div, ZZ), (dup_ff_div, QQ)])
def test_short_division_preserves_remainder(divide, domain):
    lead = True if domain == ZZ else 1
    for f in [(), (lead, 2)]:
        q, r = divide(f, (1, 0, 0), domain)
        assert q == [] and r == f


def test_ring_division_preserves_inexact_remainder():
    assert dup_rr_div((1, 2), (3, 4), ZZ) == ([], (1, 2))
    assert dup_rr_div([1, 0], [1], ZZ) == ([1, 0], [])


def test_zero_term_multiplication():
    assert dup_mul_term([1, 2], 0, -3, QQ) == []
