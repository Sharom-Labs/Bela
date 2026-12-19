"""Generating-function sequence access, retained lists and live helpers."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def module(lib):
    return importlib.import_module(f"{lib.__name__}.concrete.guess")


def test_signature():
    assert str(inspect.signature(module(sympy_bela).guess_generating_function)) == str(
        inspect.signature(module(sympy).guess_generating_function)
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_empty_sequence_raises_index_error(lib):
    with pytest.raises(IndexError, match="list index out of range"):
        module(lib).guess_generating_function([], types=[])


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_range_uses_selected_maximum(lib):
    scope = module(lib)
    assert scope.guess_generating_function([1] * 8, types=["ogf"], maxsqrtn=0.5) == {
        "ogf": 1 / (1 - lib.Symbol("x"))
    }
    with pytest.raises(TypeError, match="cannot be interpreted as an integer"):
        scope.guess_generating_function([1] * 8, types=["ogf"], maxsqrtn=1.5)
