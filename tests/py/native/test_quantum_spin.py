"""Spin spectra are shared and preserve symbolic-integer provenance."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("j", [0, 1, 2, "3/2", "-1", "1/3"])
def test_m_values(j):
    from sympy.physics.quantum.spin import m_values as reference
    from sympy_bela.sympy.physics.quantum.spin import m_values

    def result(lib, f):
        try:
            size, values = f(lib.sympify(j))
            return (
                str(size),
                type(size).__name__,
                str(values),
                [type(v).__name__ for v in values],
            )
        except ValueError as e:
            return type(e).__name__, str(e)

    assert result(sympy_bela, m_values) == result(sympy, reference)
