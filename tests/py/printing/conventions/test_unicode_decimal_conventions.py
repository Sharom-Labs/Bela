"""Shared format-width Nd data must preserve symbol subscript conventions."""

import unicodedata

import pytest
from sympy.printing.conventions import split_super_sub as reference_split
from sympy_bela.sympy.printing.conventions import split_super_sub as native_split


@pytest.mark.parametrize(
    "zero",
    [
        0x10D30,
        0x10D40,
        0x116D0,
        0x116DA,
        0x11950,
        0x11BF0,
        0x11C50,
        0x11D50,
        0x11DA0,
        0x11F50,
        0x16130,
        0x16AC0,
        0x16D70,
        0x1CCF0,
        0x1E4F0,
        0x1E5F1,
    ],
)
@pytest.mark.parametrize("pattern", ["x{}", "alpha{}", "x_{}", "x^{}", "x{}y"])
def test_unicode_decimal_symbol_parts(zero, pattern):
    digit = chr(zero + 4)
    if unicodedata.decimal(digit, None) is None:
        pytest.skip("script absent from the host Unicode database")
    name = pattern.format(digit)
    assert native_split(name) == reference_split(name)
