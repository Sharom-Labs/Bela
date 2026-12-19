"""Euler construction keeps live class factories and caller ordering."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("name", ["from_euler", "_is_extrinsic"])
def test_shared_descriptor(name):
    left = (
        sympy_bela.Quaternion.from_euler
        if name == "from_euler"
        else importlib.import_module("sympy_bela.sympy.algebras.quaternion")._is_extrinsic
    )
    right = (
        sympy.Quaternion.from_euler
        if name == "from_euler"
        else importlib.import_module("sympy.algebras.quaternion")._is_extrinsic
    )
    assert str(inspect.signature(left)) == str(inspect.signature(right))


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_length_precedes_sequence_validation(lib, monkeypatch):
    module = importlib.import_module(f"{lib.__name__}.algebras.quaternion")
    monkeypatch.setattr(
        module, "_is_extrinsic", lambda seq: pytest.fail("validation after length")
    )
    with pytest.raises(ValueError, match="3 angles must be given"):
        lib.Quaternion.from_euler([1], object())


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_exact_string_type(lib):
    validate = importlib.import_module(
        f"{lib.__name__}.algebras.quaternion"
    )._is_extrinsic

    class Sequence(str):
        def __str__(self):
            raise AssertionError("no conversion before type check")

    with pytest.raises(ValueError, match="Expected seq to be a string"):
        validate(Sequence("xyz"))
