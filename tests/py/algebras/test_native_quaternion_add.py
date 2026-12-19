"""Quaternion addition retains scalar dispatch and live construction semantics."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_descriptor():
    assert str(inspect.signature(sympy_bela.Quaternion.add)) == str(
        inspect.signature(sympy.Quaternion.add)
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_noncommutative_scalar(lib):
    n = lib.Symbol("n", commutative=False)
    with pytest.raises(ValueError, match="Only commutative expressions can be added"):
        lib.Quaternion(1, 2, 3, 4).add(n)
