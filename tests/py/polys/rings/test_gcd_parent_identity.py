"""Detached mathematical inputs retain the actual source parent until publication."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("backend", ["sympy", "sympy_bela"])
@pytest.mark.parametrize(
    "operation",
    [
        "heugcd",
        "modgcd_univariate",
        "modgcd_bivariate",
        "modgcd_multivariate",
        "func_field_modgcd",
    ],
)
def test_detached_gcd_results_keep_input_parent(backend, operation):
    package = backend
    lib = import_compat(package)
    module = importlib.import_module(
        f"{package}.polys.heuristicgcd"
        if operation == "heugcd"
        else f"{package}.polys.modulargcd"
    )
    domain = (
        lib.QQ.algebraic_field(lib.sqrt(2))
        if operation == "func_field_modgcd"
        else lib.ZZ
    )
    ring_module = importlib.import_module(f"{package}.polys.rings")
    if operation in ("modgcd_bivariate", "modgcd_multivariate"):
        parent, x, y = ring_module.ring("x,y", domain)
        f = (x + y) * (x + 1)
        g = (x + y) * (y + 1)
    else:
        parent, x = ring_module.ring("x", domain)
        f = (x + 1) * (x + 2)
        g = (x + 1) * (x + 3)
    results = getattr(module, operation)(f, g)
    assert len(results) == 3
    assert all(value.ring is parent for value in results)
    h, cff, cfg = results
    assert h * cff == f and h * cfg == g
