"""``Float(text, dps, precision)`` parsing (underscores, empty dps, binary
precision) gives SymPy's value and precision; ``mpf_norm`` rounds as SymPy's."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy.core.numbers import mpf_norm as reference
from sympy_bela.sympy.core.numbers import mpf_norm as actual


@pytest.mark.parametrize(
    "text,dps,precision",
    [
        ("1.234567890123456789", None, None),
        ("3e20", "", None),
        ("-.5", None, 80),
        ("0.0012300", "", None),
        ("1_234.5", 30, None),
    ],
)
def test_float_precision_matches_sympy(text, dps, precision):
    actual = sympy_bela.Float(text, dps, precision)
    expected = sympy.Float(text, dps, precision)
    assert actual._mpf_ == expected._mpf_
    assert actual._prec == expected._prec


@pytest.mark.parametrize("sign", [0, 1])
@pytest.mark.parametrize("mantissa", [1, 3, 15, 31, 1234567])
@pytest.mark.parametrize("prec", [2, 5, 53])
def test_mpf_norm_rounding(sign, mantissa, prec):
    value = (sign, mantissa, -20, mantissa.bit_length())
    assert actual(value, prec) == reference(value, prec)


@pytest.mark.parametrize("value", [(0, 0, 0, 0), (0, 0, -456, -2), (1, 0, -789, -3)])
def test_mpf_norm_special_values(value):
    assert actual(value, None) == reference(value, None)
