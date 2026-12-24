"""The unsigned infinity in numeric functions."""

import math

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("module", ["mpmath", "math", "numpy"])
def test_unsigned_infinity_is_not_a_number(module):
    pytest.importorskip(module)
    assert math.isnan(s.lambdify(s.Symbol("x"), s.zoo, module)(1))
