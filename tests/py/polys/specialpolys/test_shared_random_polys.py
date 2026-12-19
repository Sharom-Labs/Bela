"""Random polynomial operations consume the exact shared CPython stream."""

import importlib
import random

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("seed", [0, 42, 2**100 + 7])
@pytest.mark.parametrize("polys", [False, True])
def test_random_poly_leading_resampling_and_following_stream(seed, polys):
    observations = []
    for name in ("sympy_bela", "sympy"):
        library = import_compat(name)
        operation = importlib.import_module(name + ".polys.specialpolys").random_poly
        random.seed(seed)
        poly = operation(library.Symbol("x"), 4, -1, 1, polys=polys)
        observations.append((str(poly), random.random()))
    assert observations[0] == observations[1]


@pytest.mark.parametrize("seed", [0, 42, 2**100 + 7])
@pytest.mark.parametrize("domain", ["ZZ", "QQ", "GF(2)"])
def test_dense_random_resampling_and_stdlib_state(seed, domain):
    observations = []
    for name in ("sympy_bela", "sympy"):
        library = import_compat(name)
        operation = importlib.import_module(name + ".polys.densebasic").dup_random
        ground = library.GF(2) if domain == "GF(2)" else getattr(library, domain)
        random.seed(seed)
        values = operation(4, -2, 2, ground)
        observations.append((list(map(str, values)), random.random()))
    assert observations[0] == observations[1]


@pytest.mark.parametrize("seed", [0, 42, 2**100 + 7])
@pytest.mark.parametrize("method", ["gf_random", "gf_irreducible"])
def test_seeded_draws_and_following_stream_state(seed, method):
    observations = []
    for name in ("sympy_bela", "sympy"):
        library = import_compat(name)
        rng = importlib.import_module(name + ".core.random")
        operations = importlib.import_module(name + ".polys.galoistools")
        rings = importlib.import_module(name + ".polys.rings")
        rng.seed(seed)
        first = getattr(operations, method)(3, 5, library.ZZ)
        following = rng.uniform(0, 1)
        ring, _ = rings.ring("x", library.GF(5))
        second = getattr(ring, method)(3)
        observations.append(
            (list(map(int, first)), following, str(second), rng.uniform(0, 1))
        )
    assert observations[0] == observations[1]
