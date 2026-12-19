"""Euler projection preserves callback capture, flags and singularity ordering."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_metadata():
    assert str(inspect.signature(sympy_bela.Quaternion.to_euler)) == str(
        inspect.signature(sympy.Quaternion.to_euler)
    )
    assert inspect.cleandoc(sympy_bela.Quaternion.to_euler.__doc__) == inspect.cleandoc(
        sympy.Quaternion.to_euler.__doc__
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_zero_precedes_sequence_and_flags(lib):
    class Bomb:
        def __bool__(self):
            raise AssertionError("premature flag")

    class Receiver:
        def is_zero_quaternion(self):
            return True

    with pytest.raises(ValueError, match="Cannot convert a quaternion with norm 0"):
        lib.Quaternion.to_euler(Receiver(), object(), Bomb(), Bomb())
