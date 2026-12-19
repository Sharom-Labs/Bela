"""Normalization retains norm state and invokes live arithmetic callbacks."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_shared_descriptor():
    assert str(inspect.signature(sympy_bela.Quaternion.normalize)) == str(
        inspect.signature(sympy.Quaternion.normalize)
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_fixed_norm_state(lib):
    q = lib.Quaternion(1, 2, 2, 0, norm=3)
    result = q.normalize()
    assert result == lib.Quaternion(
        lib.Rational(1, 3), lib.Rational(2, 3), lib.Rational(2, 3), 0
    )
    assert result._norm == 1
    assert result is not q
    assert q._norm == 3
    assert result.real_field is True


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_complex_scalar_embedding(lib):
    q = lib.Quaternion(lib.I, 0, 0, 0)
    assert q.normalize() == lib.Quaternion(0, -lib.I, 0, 0)
    complex_q = lib.Quaternion(lib.I, 0, 0, 0, real_field=False)
    assert complex_q.normalize() == lib.Quaternion(1, 0, 0, 0)
