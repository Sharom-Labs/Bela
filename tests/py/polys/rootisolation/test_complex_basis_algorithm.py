"""Internal gcd-free edge bases preserve canonical complex rectangles."""

import importlib
import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("degree", [4, 6, 8, 10])
@pytest.mark.parametrize("blackbox", [False, True])
def test_edge_basis_keeps_source_rectangles(degree, blackbox):
    rng = random.Random(degree)
    f = [1, *(rng.randrange(-5, 6) for _ in range(degree - 1)), 1]
    observations = []
    for lib in (sympy, sympy_bela):
        module = importlib.import_module(f"{lib.__name__}.polys.rootisolation")
        roots = module.dup_isolate_complex_roots_sqf(f, lib.ZZ, blackbox=blackbox)
        if blackbox:
            roots = [
                (str(root.as_tuple()), str(root.refine().as_tuple())) for root in roots
            ]
        observations.append(str(roots))
    assert observations[0] == observations[1]


@pytest.mark.parametrize("degree", [6, 8])
def test_all_roots_printing_and_order_remain_source_exact(degree):
    results = []
    for lib in (sympy, sympy_bela):
        x = lib.Symbol("x")
        results.append(str(lib.Poly(x**degree + x + 1, x).all_roots(radicals=False)))
    assert results[0] == results[1]
