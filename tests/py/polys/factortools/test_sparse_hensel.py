"""Multivariate factorization with sparse Hensel lifting (Monagan and
Tuncer's MTSHL) gives exactly SymPy's factor lists: irreducible polynomials
whose univariate images split (the Kerr metric's trigsimp polynomials),
random products of sparse factors in 3 to 8 variables, non-monic and
equal-degree factors. The pinned reference computation seeds SymPy so its
own Wang lifting stays fast.
"""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

G7 = "x2 + x0*x1*x3 + x0**2*x1**2*x4 + x0**3*x1**3*x5 + x0**4*x1**4*x6"

KERR5 = (
    "9*x0**8 - 6*x0**7*x2 - 15*x0**6*x1**2*x4**2 + 24*x0**6*x1**2"
    " + 10*x0**5*x1**2*x2*x4**2 - 10*x0**5*x1**2*x2 + 7*x0**4*x1**4*x3**4"
    " - 4*x0**4*x1**4*x4**4 - 7*x0**4*x1**4*x4**2 + 11*x0**4*x1**4"
    " - 2*x0**3*x1**4*x2*x3**4 + 5*x0**2*x1**6*x3**4*x4**2"
    " + 2*x0**2*x1**6*x3**4 - 2*x0**2*x1**6*x4**6 + 2*x0**2*x1**6*x4**4"
    " + 2*x0**2*x1**6*x4**2 - 2*x0**2*x1**6 + 2*x0*x1**6*x2*x3**6"
    " + 5*x1**8*x3**4*x4**2 - 5*x1**8*x3**4 - 2*x1**8*x4**6"
    " + 6*x1**8*x4**4 - 6*x1**8*x4**2 + 2*x1**8"
)

KERR7 = (
    "40*x0**8*x4*x6 + 16*x0**8*x5 - 16*x0**7*x2*x4*x6 - 16*x0**7*x2*x5"
    " + 12*x0**6*x1**2*x3*x5 + 72*x0**6*x1**2*x4**3*x6"
    " + 16*x0**6*x1**2*x4**2*x5 + 32*x0**6*x1**2*x4*x6**3"
    " + 8*x0**6*x1**2*x4*x6 + 28*x0**6*x1**2*x5"
    " - 16*x0**5*x1**2*x2*x4**3*x6 - 32*x0**5*x1**2*x2*x4**2*x5"
    " + 6*x0**4*x1**4*x3**2*x5 + 24*x0**4*x1**4*x3*x5"
    " + 24*x0**4*x1**4*x4**5*x6 + 8*x0**4*x1**4*x4**4*x5"
    " + 64*x0**4*x1**4*x4**3*x6**3 + 8*x0**4*x1**4*x4**3*x6"
    " + 16*x0**4*x1**4*x4**2*x5 + 32*x0**4*x1**4*x4*x6**3"
    " - 32*x0**4*x1**4*x4*x6 + 18*x0**4*x1**4*x5"
    " + 16*x0**3*x1**4*x2*x4**5*x6 - 16*x0**3*x1**4*x2*x4**4*x5"
    " + x0**2*x1**6*x3**3*x5 + 9*x0**2*x1**6*x3**2*x5"
    " + 15*x0**2*x1**6*x3*x5 - 8*x0**2*x1**6*x4**7*x6"
    " + 32*x0**2*x1**6*x4**5*x6**3 - 8*x0**2*x1**6*x4**5*x6"
    " + 8*x0**2*x1**6*x4**4*x5 + 64*x0**2*x1**6*x4**3*x6**3"
    " - 64*x0**2*x1**6*x4**3*x6 + 7*x0**2*x1**6*x5"
    " + 16*x0*x1**6*x2*x4**7*x6 + x1**8*x3**3*x5 + 3*x1**8*x3**2*x5"
    " + 3*x1**8*x3*x5 - 8*x1**8*x4**7*x6 + 32*x1**8*x4**5*x6**3"
    " - 32*x1**8*x4**5*x6 + x1**8*x5"
)

EDGE = [
    # non-monic leading coefficients in x0
    "(x0**2*x1*x2 + 2*x1 + x3 + 1)*(3*x0**3*x2*x4 - x1 + x2**2 + 5)*(x0*x3**2 + x4 - 4)",
    # several factors of the same degree in x0
    "(x0**2 + x1*x2 + 1)*(x0**2 + x3*x4 - 2)*(x0**2 + x1 + x4 + 3)*(x0**2 - x2*x3 + 4)",
    # a factor whose images split for many evaluation points
    "(x0**2 - x1**2*x2 + 3*x1)*(x0*x1 + x2*x3 + 1)*(x0 - x4)",
    # factors with a common leading coefficient, and integer content
    "6*(x1*x3*x0**2 + x2 + 1)*(x1*x3*x0**2 + x4 - 1)",
    # a zero evaluation point is likely (few variables per term)
    (
        "(x0**2*x1 + 2*x0**2 + x2*x3 + 3*x1 + 1)"
        "*(x0**2*x3 - 3*x0**2 - x1*x2**2 + 2*x2 + 5)"
        "*(x0*x2 + 5*x0 + x1*x3**2 + 7)"
    ),
]


def _random_sparse(rnd, n, nterms, deg):
    terms = set()
    out = []
    while len(out) < nterms:
        e = [0] * n
        for _ in range(rnd.randint(0, deg)):
            e[rnd.randrange(n)] += 1
        if tuple(e) in terms:
            continue
        terms.add(tuple(e))
        c = rnd.choice([-1, 1]) * rnd.randint(1, 30)
        out.append(f"({c})" + "".join(f"*x{i}**{k}" for i, k in enumerate(e) if k))
    return " + ".join(out)


def _random_products():
    rnd = random.Random(2025)
    cases = []
    for n in range(3, 9):
        for _ in range(3):
            factors = []
            for _ in range(rnd.randint(2, 3)):
                j = rnd.randrange(1, n)
                # drop x_j from a and b: the factor is linear in x_j
                a = _random_sparse(rnd, n, 3, 3).replace(f"*x{j}**", "*1**")
                b = _random_sparse(rnd, n, 3, 3).replace(f"*x{j}**", "*1**")
                factors.append(f"(({a})*x{j} + x0**{rnd.randint(1, 3)} + {b})")
            cases.append((n, "*".join(factors)))
    return cases


def _factor_list(M, n, src):
    if M is sympy:
        random.seed(0)
        sympy.core.random.seed(0)
    xs = M.symbols(f"x0:{n}")
    expr = M.expand(eval(src, {f"x{i}": x for i, x in enumerate(xs)}))
    return M.srepr(M.factor_list(expr))


def _compare_factor_list(n, src, stored_sympy_reference):
    actual = _factor_list(sympy_bela, n, src)
    expected = stored_sympy_reference(
        "factor_list of an expanded sparse polynomial, with seed 0 (srepr)",
        {"variables": n, "source": src},
        lambda: _factor_list(sympy, n, src),
    )
    assert actual == expected


@pytest.mark.parametrize(
    ("n", "src"),
    [(7, G7), (5, KERR5), (7, KERR7)] + [(5, e) for e in EDGE],
    ids=["g7", "kerr5", "kerr7"] + [f"edge{i}" for i in range(len(EDGE))],
)
def test_same_as_sympy(n, src, stored_sympy_reference):
    _compare_factor_list(n, src, stored_sympy_reference)


_PRODUCTS = _random_products()


@pytest.mark.parametrize(
    ("n", "src"), _PRODUCTS, ids=[f"{n}vars-{i}" for i, (n, _) in enumerate(_PRODUCTS)]
)
def test_random_sparse_products(n, src, stored_sympy_reference):
    _compare_factor_list(n, src, stored_sympy_reference)
