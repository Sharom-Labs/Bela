"""Resultants of polynomials in `v` over ZZ[u] and QQ[u] by evaluation,
interpolation and Chinese remaindering modulo word-size primes, against
SymPy's subresultant PRS in descending degree order: a
fixed-seed fuzz with shared factors (zero resultants), and the resultant
`log_to_real` takes for a rational function with many linear factors.
"""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _poly(rng, dv, du, rat):
    terms = []
    for i in range(dv + 1):
        for j in range(du + 1):
            if rng.random() < 0.6 or (i == dv and j == 0):
                c = rng.randint(-20, 20)
                if c == 0:
                    continue
                cs = f"({c})" if not rat else f"Rational({c}, {rng.randint(1, 6)})"
                terms.append(f"{cs}*v**{i}*u**{j}")
    return "+".join(terms) or "v"


def _cases():
    rng = random.Random(20261101)
    cases = []
    for _ in range(80):
        rat = rng.random() < 0.3
        f = _poly(rng, rng.randint(1, 9), rng.randint(0, 5), rat)
        g = _poly(rng, rng.randint(1, 9), rng.randint(0, 5), rat)
        if rng.random() < 0.2:
            h = _poly(rng, 1, 2, False)
            f, g = f"({f})*({h})", f"({g})*({h})"
        cases.append((f, g))
    return cases


def run(M, f, g):
    u, v = M.symbols("u v")
    ns = {"u": u, "v": v, "Rational": M.Rational}
    return M.srepr(M.resultant(M.expand(eval(f, ns)), M.expand(eval(g, ns)), v))


def ordered_reference(f, g):
    # Pinned 1.14 loses the scalar sign when its PRS swaps two odd degrees.
    # Use its nonswapping path, then apply Sylvester row-block parity.
    u, v = sympy.symbols("u v")
    ns = {"u": u, "v": v, "Rational": sympy.Rational}
    a, b = (sympy.expand(eval(text, ns)) for text in (f, g))
    m, n = sympy.degree(a, v), sympy.degree(b, v)
    if m < n:
        return sympy.srepr((-1) ** (m * n) * sympy.resultant(b, a, v))
    return sympy.srepr(sympy.resultant(a, b, v))


def _compare_ordered_resultant(f, g, stored_sympy_reference):
    actual = run(sympy_bela, f, g)
    expected = stored_sympy_reference(
        "ordered resultant in v, with row-block parity for degree swaps (srepr)",
        {"f": f, "g": g},
        lambda: ordered_reference(f, g),
    )
    assert actual == expected


@pytest.mark.parametrize(("f", "g"), _cases())
def test_same_as_sympy(f, g, stored_sympy_reference):
    _compare_ordered_resultant(f, g, stored_sympy_reference)


@pytest.mark.parametrize(
    ("f", "g"),
    [
        # Widely different column scales, including both small/large roots.
        ("v**5 + 2**300*u*v + 1", "v**4 + 2**210*v + u**2"),
        ("1 + 2**300*u*v**4 + v**5", "1 + 2**210*v**3 + u**2*v**4"),
        # Negative coefficients and rational denominators must not be lost
        # when the squared coefficient bound is rounded upwards.
        ("v**5/3 - u*v**3/7 + (u**3-1)/11", "v**4/13 + u*v/17 - 1"),
        ("u**4*v**5 - v**2 + u/19", "(u-1)*v**3 + Rational(1,23)"),
        # Leading coefficients vanish at the first several evaluation points.
        ("u*(u-1)*(u-2)*v**5 + u**4*v - 1", "(u-3)*v**4 + u*v + 1"),
        # Entire leading coefficient disappears modulo the first CRT prime.
        ("2147483647*u*v**5 + v + u**2", "v**4 - u*v + 1"),
        # Zero resultants (both a zero Sylvester column and a non-monomial
        # common factor), and a constant-in-u resultant.
        ("v*(v**4 + u**3)", "v*(v**3-u+1)"),
        ("(v+u)*(v**4-u*v+1)", "(v+u)*(v**3+u**2)"),
        ("v**5+1", "v**4+2"),
        # Odd degree swap must restore the ordered determinant sign.
        ("v**3 + u", "v**5 + u*v + 2"),
        # Total-degree bound must never discard high or sparse u terms.
        ("u**15*v**5 + u*v + 1", "u**9*v**4 - v**2 + 1"),
        ("v**5 + u**12", "v**4 + u**11"),
    ],
)
def test_adversarial_bounds(f, g, stored_sympy_reference):
    _compare_ordered_resultant(f, g, stored_sympy_reference)


@pytest.mark.parametrize("n", [5, 8])
def test_log_to_real_resultant(n, stored_sympy_reference):
    # c and d of q(u + I*v) = c + I*d for q with roots -1, ..., -n.
    def parts(M):
        u, v, t = M.symbols("u v t")
        q = M.expand(M.prod([t + i for i in range(1, n + 1)]).subs(t, u + M.I * v))
        c, d = M.collect(q, M.I, evaluate=False).get(M.S.One), q.coeff(M.I)
        return M.srepr(M.resultant(c, M.expand(d), v))

    actual = parts(sympy_bela)
    expected = stored_sympy_reference(
        "resultant in v of the real and imaginary parts of prod(u + I*v + i) (srepr)",
        {"n": n},
        lambda: parts(sympy),
    )
    assert actual == expected
