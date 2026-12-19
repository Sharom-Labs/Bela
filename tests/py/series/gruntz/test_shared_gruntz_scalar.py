"""Gruntz exact signatures and Python scalar-kind policy."""

import importlib
import inspect

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize(
    "name", ["compare", "limitinf", "mrv_leadterm", "sign", "moveup"]
)
def test_signature(name):
    actual, reference = [
        getattr(importlib.import_module(f"{p}.series.gruntz"), name)
        for p in ("sympy_bela", "sympy")
    ]
    assert inspect.signature(actual) == inspect.signature(reference)


@pytest.mark.parametrize("package", ["sympy_bela", "sympy"])
def test_sign_output_and_input_kinds(package):
    s = import_compat(package)
    sign = importlib.import_module(f"{package}.series.gruntz").sign
    x, a = s.symbols("x a")
    assert type(sign(s.exp(x), x)) is int
    assert sign(s.exp(x), x) == 1
    assert sign(a, x) == s.sign(a)
    with pytest.raises(TypeError, match="e should be an instance of Basic"):
        sign(1, x)
