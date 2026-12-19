"""Pure-vector geometry preserves source dispatch and constructor capture."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("name", ["vector_coplanar", "parallel", "orthogonal"])
def test_signature_and_documentation(name):
    actual = getattr(sympy_bela.Quaternion, name)
    expected = getattr(sympy.Quaternion, name)
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))
    assert inspect.cleandoc(actual.__doc__) == inspect.cleandoc(expected.__doc__)
