"""Matrices of polynomials with Gaussian rational coefficients.

The 6x6 matrix is sympy_benchmarks' `slow_benchmarks/matrices.py` `D`
(entries linear in x, y, z). In expression arithmetic its 16th power and
its rref took over a minute, and its null space about 50 seconds.
"""

import random

import pytest
import sympy_bela.sympy as sympy_bela

D_ROWS = [
    "-3/4, 45/32 - 37*I/16, 1/4 + x/2, -129/64 - 9*y/64, 1/4 - 5*z/16, 65/128 + 87*I/64",
    "-149/64 + 49*z/32, -177/128 - 1369*I/128, 125/64 + 87*x/64, -2063/256 + 541*y/128,"
    " 85/256 - 33*z/16, 805/128 + 2415*I/512",
    "1/2 - z, 9/4 + 55*I/16, -3/4, 45/32 - 37*x/16, 1/4 + y/2, -129/64 - 9*z/64",
    "-5/8 - 39*y/16, 2473/256 + 137*z/64, -149/64 + 49*I/32, -177/128 - 1369*x/128,"
    " 125/64 + 87*y/64, -2063/256 + 541*z/128",
    "1 + y, -19/4 + 5*z/4, 1/2 - I, 9/4 + 55*x/16, -3/4, 45/32 - 37*y/16",
    "21/8 + x, -537/64 + 143*y/16, -5/8 - 39*z/16, 2473/256 + 137*I/64,"
    " -149/64 + 49*x/32, -177/128 - 1369*y/128",
]


def benchmark_d():
    return sympy_bela.Matrix(sympy_bela.S("[" + ", ".join(f"[{r}]" for r in D_ROWS) + "]"))


def check_power(n, budget=None):
    from time import perf_counter

    d = benchmark_d()
    start = perf_counter()
    power = d**n
    if budget is not None:
        assert perf_counter() - start < budget
    x, y, z = sympy_bela.symbols("x y z")
    # Intermediate simplification leaves expanded polynomials.
    assert all(sympy_bela.expand(e) == e for e in power)
    rng = random.Random(n)
    for _ in range(2):
        point = {
            s: sympy_bela.Rational(rng.randint(-9, 9), rng.randint(1, 5)) for s in (x, y, z)
        }
        assert power.subs(point) == d.subs(point) ** n


def test_gaussian_polynomial_power_is_expanded_and_exact():
    check_power(4)


@pytest.mark.slow
@pytest.mark.timeout(30)
def test_gaussian_polynomial_sixteenth_power():
    check_power(16, budget=1.2)


@pytest.mark.timeout(10)
def test_gaussian_polynomial_elimination_of_an_invertible_matrix():
    d = benchmark_d()
    reduced, pivots = d.rref()
    assert reduced == sympy_bela.eye(6)
    assert pivots == tuple(range(6))
    assert d.nullspace() == []
    assert d.rank() == 6
    assert d.columnspace() == [d[:, j] for j in range(6)]


@pytest.mark.timeout(10)
def test_gaussian_polynomial_rank_of_a_singular_matrix():
    d = benchmark_d()
    # Rank 5: the third column is a combination of the first two.
    singular = d.copy()
    singular[:, 2] = (1 + sympy_bela.I) * d[:, 0] - sympy_bela.Rational(1, 3) * d[:, 1]
    assert singular.rank() == 5
    columns = [singular[:, j] for j in (0, 1, 3, 4, 5)]
    assert singular.columnspace() == columns
    assert singular.T.rank() == 5
