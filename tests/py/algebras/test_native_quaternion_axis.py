"""Axis construction preserves vector protocols and live factory lookup."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_signature():
    assert str(inspect.signature(sympy_bela.Quaternion.axis)) == str(
        inspect.signature(sympy.Quaternion.axis)
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_subclass_axis_is_base_quaternion(lib):
    class Rotation(lib.Quaternion):
        pass

    q = Rotation(1, 0, 3, 0)
    result = q.axis()
    assert type(result) is lib.Quaternion
    assert result.args == (0, 0, 1, 0)
    assert q.args == (1, 0, 3, 0)
