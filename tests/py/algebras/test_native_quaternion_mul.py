"""Live quaternion multiplication dispatch, fixed norms and field read order."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("name", ["mul", "_generic_mul"])
def test_signatures_and_documentation(name):
    actual = getattr(sympy_bela.Quaternion, name)
    expected = getattr(sympy.Quaternion, name)
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))
    assert inspect.cleandoc(actual.__doc__) == inspect.cleandoc(expected.__doc__)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_fixed_norm_product(lib):
    left = lib.Quaternion(4, 0, 3, 0, norm=5)
    right = lib.Quaternion(0, 0, 0, 2)
    result = left.mul(right)
    assert result._norm == 10
    assert result.args == (0, 6, 0, 8)
    assert left._norm == 5 and right._norm is None
