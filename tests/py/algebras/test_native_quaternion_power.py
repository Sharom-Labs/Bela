"""Quaternion powers retain caller identity, dispatch and error ordering."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("name", ["pow", "inverse", "_eval_conjugate"])
def test_signature_and_documentation(name):
    actual = getattr(sympy_bela.Quaternion, name)
    expected = getattr(sympy.Quaternion, name)
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))
    assert inspect.cleandoc(actual.__doc__) == inspect.cleandoc(expected.__doc__)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_power_one_is_identity(lib):
    q = lib.Quaternion(4, 0, 3, 0, norm=5)
    assert q.pow(1) is q
    assert q.pow(2)._norm == 25
    assert q.pow(-1)._norm == lib.Rational(1, 5)
