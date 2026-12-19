"""Caller protocols and lazy validation of successive-ratio interpolation."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_metadata():
    actual = importlib.import_module("sympy_bela.sympy.concrete.guess").guess
    expected = importlib.import_module("sympy.concrete.guess").guess
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))
    assert inspect.cleandoc(actual.__doc__) == inspect.cleandoc(expected.__doc__)


@pytest.mark.parametrize(
    "options", [{"niter": None}, {"niter": 1.5}, {"niter": False}, {"variables": 1}]
)
def test_validation_against_reference(options):
    results = []
    for lib in [sympy, sympy_bela]:
        module = importlib.import_module(f"{lib.__name__}.concrete.guess")
        try:
            results.append(("ok", str(module.guess([1, 2, 3, 4], **options))))
        except (TypeError, ValueError) as error:
            results.append((type(error).__name__, str(error)))
    assert results[0] == results[1]
