"""Moment certificates for Gaussian rules close to their support boundaries."""

import random
from itertools import pairwise

import pytest
import sympy_bela.sympy as s
from mpmath import mp
from sympy_bela.sympy.integrals.quadrature import gauss_gen_laguerre, gauss_jacobi


def check_moments(nodes, weights, n, moment, ratio, tol):
    assert len(nodes) == len(weights) == n
    assert all(a < b for a, b in pairwise(nodes))
    assert all(w > 0 for w in weights)
    for k in range(2 * n):
        value = mp.fsum(w * x**k for x, w in zip(nodes, weights, strict=True))
        assert abs(value / moment - 1) < tol, (k, value, moment)
        moment *= ratio(k)


def laguerre_cases():
    rng = random.Random(220041)
    return [(4, 40, 1, 20)] + [
        (n, rng.randint(35, 52), rng.randint(1, 9), rng.randint(18, 24))
        for n in range(2, 7)
    ]


@pytest.mark.parametrize("n, power, numerator, digits", laguerre_cases())
def test_laguerre_positive_rule_integrates_monomials(n, power, numerator, digits):
    alpha = -1 + s.Rational(numerator, 10**power)
    nodes, weights = gauss_gen_laguerre(n, alpha, digits)
    with mp.workdps(100):
        x, w = ([mp.mpf(str(v)) for v in values] for values in (nodes, weights))
        eps = mp.mpf(numerator) / 10**power
        tol = mp.mpf(10) ** (3 - digits)
        assert 0 < x[0]
        assert abs(x[0] / (eps / n) - 1) < tol
        check_moments(x, w, n, mp.gamma(eps), lambda k: eps + k, tol)


def jacobi_cases():
    rng = random.Random(230241)
    fixed = [
        (1, 40, 1, 1, 15, 20),
        (1, 40, 1, 40, 1, 20),
        (2, 40, 1, 1, 15, 20),
        (3, 40, 1, 40, 1, 20),
        (4, 40, 1, 1, 15, 20),
    ]
    return fixed + [
        (n, rng.randint(35, 52), rng.randint(1, 9), *other, rng.randint(18, 24))
        for n in range(2, 7)
        for other in [(1, 15), (rng.randint(35, 52), rng.randint(1, 9))]
    ]


@pytest.mark.parametrize(
    "case",
    [
        pytest.param(
            case, id=f"case{i}", marks=pytest.mark.slow if case[0] >= 5 else ()
        )
        for i, case in enumerate(jacobi_cases())
    ],
)
def test_jacobi_moments_at_integrability_boundary(case):
    n, a_power, a_num, b_power, b_num, digits = case
    a = s.Rational(a_num, 10**a_power)
    b = s.Rational(b_num, 10**b_power)
    left = gauss_jacobi(n, a - 1, b - 1, digits)
    right = gauss_jacobi(n, b - 1, a - 1, digits)
    with mp.workdps(digits + max(a_power, b_power) + 40):
        a1 = mp.mpf(a_num) / 10**a_power
        b1 = mp.mpf(b_num) / 10**b_power
        mass = mp.power(2, a1 + b1 - 1) * mp.beta(b1, a1)
        tol = mp.power(10, 3 - digits)
        x, w, y, v = ([mp.mpf(str(t)) for t in seq] for seq in (*left, *right))
        for nodes, weights, first in ((x, w, b1), (y, v, a1)):
            assert -1 < nodes[0] <= nodes[-1] < 1
            # The unit-interval transform has successive normalized beta moments.
            check_moments(
                [(1 + t) / 2 for t in nodes],
                weights,
                n,
                mass,
                lambda k, first=first: (first + k) / (a1 + b1 + k),
                tol,
            )
        for xl, xr in zip(x, reversed(y), strict=True):
            assert abs(xl + xr) < tol * (1 - abs(xl))
        for wl, wr in zip(w, reversed(v), strict=True):
            assert abs(wl / wr - 1) < tol
