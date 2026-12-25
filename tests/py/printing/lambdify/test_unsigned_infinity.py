"""The unsigned infinity in numeric functions."""

import math

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("module", ["mpmath", "numpy", "scipy"])
def test_unsigned_infinity_is_not_a_number(module):
    pytest.importorskip(module)
    with pytest.raises(KeyError, match="ComplexInfinity"):
        s.lambdify(s.Symbol("x"), s.zoo, module)


def test_math_retains_its_legacy_nan_encoding():
    assert math.isnan(s.lambdify(s.Symbol("x"), s.zoo, "math")(1))
