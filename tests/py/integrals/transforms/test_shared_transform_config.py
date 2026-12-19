"""Shared transform constant methods (a, b) keep SymPy's signatures."""

import importlib
import inspect

import pytest

PATHS = [
    "FourierTransform.b",
    "InverseFourierTransform.b",
    "SineTransform.a",
    "InverseSineTransform.a",
    "CosineTransform.a",
    "InverseCosineTransform.a",
]


@pytest.mark.parametrize("path", PATHS)
def test_signature(path):
    cls, name = path.split(".")
    actual, reference = [
        getattr(
            getattr(importlib.import_module(f"{p}.integrals.transforms"), cls), name
        )
        for p in ("sympy_bela", "sympy")
    ]
    assert inspect.signature(actual) == inspect.signature(reference)
