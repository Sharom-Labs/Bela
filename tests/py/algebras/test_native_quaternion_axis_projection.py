"""Axis extraction preserves normalization and function-binding order."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_metadata():
    assert str(inspect.signature(sympy_bela.Quaternion.to_axis_angle)) == str(
        inspect.signature(sympy.Quaternion.to_axis_angle)
    )
    assert inspect.cleandoc(sympy_bela.Quaternion.to_axis_angle.__doc__) == inspect.cleandoc(
        sympy.Quaternion.to_axis_angle.__doc__
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_supplied_norm_and_quaternion_identity(lib):
    q = lib.Quaternion(1, 1, 1, 1, norm=2)
    assert q.to_axis_angle() == ((lib.sqrt(3) / 3,) * 3, 2 * lib.pi / 3)
    assert q.a == 1 and q._norm == 2
