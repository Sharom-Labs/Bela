"""Stirling numbers of a negative number of parts are zero."""

import pytest
from sympy_bela.sympy.functions.combinatorial.numbers import stirling


@pytest.mark.parametrize("n", [0, 1, 2, 4, 10])
@pytest.mark.parametrize("k", [-1, -2, -3, -9])
@pytest.mark.parametrize("options", [{}, {"kind": 1}, {"signed": True}])
def test_negative_k(n, k, options):
    assert stirling(n, k, **options) == 0
