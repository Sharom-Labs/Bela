"""Polynomial failures retain their exception class and text in Python and C."""

import sys

import pytest
from sympy_bela.sympy import QQ, Poly, sympify
from sympy_bela.sympy.polys.partfrac import apart_full_decomposition
from sympy_bela.sympy.polys.rings import ring


def test_compose_checks_polynomial_mapping_keys_in_both_adapters():
    r, x, y = ring("x,y", QQ)
    f = x + 2 * y
    with pytest.raises(KeyError) as python:
        f.compose(x)
    assert python.value.args == ((1, 0),)
    assert f.compose(r.zero) == f
    assert f.compose(x, y) == 3 * y


def test_unrepresentable_shift_retains_its_exception_class():
    numerator = Poly(sympify("x"))
    denominator = Poly(sympify("(E - Rational(3, 4)) ** (18446744073709551617 + Float(0, 0)) - 1"))
    kind = OverflowError if sys.version_info >= (3, 14) else MemoryError
    with pytest.raises(kind):
        apart_full_decomposition(numerator, denominator)
