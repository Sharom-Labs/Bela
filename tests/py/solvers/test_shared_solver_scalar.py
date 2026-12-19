"""Shared scalar solver signatures and container results."""

import importlib
import inspect

import pytest
from compat_imports import import_compat

PATHS = [
    "pde.pde_separate",
    "pde.pde_separate_add",
    "pde.pde_separate_mul",
    "ode.ode.solve_ics",
    "ode.ode.odesimp",
    "solveset._invert",
]


@pytest.mark.parametrize("path", PATHS)
def test_exact_signature(path):
    home, name = path.rsplit(".", 1)
    actual, reference = [
        getattr(importlib.import_module(f"{lib}.solvers.{home}"), name)
        for lib in ("sympy_bela", "sympy")
    ]

    def shape(fn):
        return [
            (p.name, p.kind, str(p.default))
            for p in inspect.signature(fn).parameters.values()
        ]

    assert shape(actual) == shape(reference)


@pytest.mark.parametrize("lib", ["sympy_bela", "sympy"])
def test_ics_output_is_substitutable(lib):
    s = import_compat(lib)
    solve_ics = importlib.import_module(f"{lib}.solvers.ode.ode").solve_ics
    x, C1, C2 = s.symbols("x C1 C2")
    f = s.Function("f")
    out = solve_ics([s.Eq(f(x), C1 + C2 * x)], [f(x)], [C1, C2], {f(0): 2, f(1): 5})
    assert out == {C1: 2, C2: 3}
    assert (C1 + C2 * x).subs(out).subs(x, 1) == 5
