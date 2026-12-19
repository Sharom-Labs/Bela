"""Symbolic constructor defaults reach virtual setters without int coercion."""

import importlib
import inspect

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("backend", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("kind", ["LinearSpring", "DuffingSpring"])
def test_symbolic_zero_constructor_default(backend, kind):
    root = import_compat(backend)
    m = importlib.import_module(f"{backend}.physics.mechanics")
    cls = getattr(m, kind)
    assert (
        inspect.signature(cls).parameters["equilibrium_length"].default is root.S.Zero
    )
    path = m.LinearPathway(m.Point("P"), m.Point("Q"))
    args = (1, path) if kind == "LinearSpring" else (1, 2, path)
    assert cls(*args).equilibrium_length is root.S.Zero
