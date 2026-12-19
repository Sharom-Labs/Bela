"""Polynomial-system matrix writes propagate Python's checked index error."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("coefficient", [1, 2, -1])
def test_imaginary_power_system_column(coefficient):
    errors = []
    for M in (sympy, sympy_bela):
        x, y = M.symbols("x y")
        expr = M.im(y + coefficient * M.arg(x) ** x)
        with pytest.raises(IndexError) as info:
            M.solve(expr, x)
        errors.append(str(info.value))
    assert errors[1] == errors[0]
