"""Exact scalar-wrapper signatures and factoring flag propagation."""

import importlib
import inspect

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize(
    "path", ["series.aseries.aseries", "simplify.simplify.factor_sum"]
)
def test_signature(path):
    home, name = path.rsplit(".", 1)
    actual, reference = [
        getattr(importlib.import_module(f"{lib}.{home}"), name)
        for lib in ("sympy_bela", "sympy")
    ]

    def shape(f):
        return [
            (p.name, p.kind, str(p.default))
            for p in inspect.signature(f).parameters.values()
        ]

    assert shape(actual) == shape(reference)


@pytest.mark.parametrize("package", ["sympy_bela", "sympy"])
def test_factored_sum_equals_supplied_limits_form(package):
    s = import_compat(package)
    factor_sum = importlib.import_module(f"{package}.simplify.simplify").factor_sum
    x, y = s.symbols("x y")
    assert factor_sum(s.Sum(x * y, (x, 1, 3))) == factor_sum(x * y, [(x, 1, 3)])
    assert factor_sum([2 * x + 2 * y]) == [s.Mul(2, x + y, evaluate=False)]
