"""Source protocol and substitution behavior of discrete index changes."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def owner(lib):
    return importlib.import_module(
        f"{lib.__name__}.concrete.expr_with_intlimits"
    ).ExprWithIntLimits


def test_descriptor():
    assert str(inspect.signature(owner(sympy_bela).change_index)) == str(
        inspect.signature(owner(sympy).change_index)
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_affine_substitution_and_value(lib):
    x, y = lib.symbols("x y")
    original = lib.Sum(x**2, (x, 1, 5))
    for transform in (x + 3, -x - 2):
        changed = original.change_index(x, transform, y)
        assert changed.doit() == original.doit()
        assert changed.limits[0][0] == y
