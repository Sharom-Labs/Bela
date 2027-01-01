"""The function expand on matrix expressions gives what the method gives."""

import pytest
import sympy_bela.sympy as sp

K, L, M = (sp.MatrixSymbol(name, 2, 2) for name in "KLM")
x, y = sp.symbols("x y")


@pytest.mark.parametrize("e", [M * K + M * L, M * (K + L)])
def test_products_of_matrix_symbols(e):
    assert sp.expand(e) == M * K + M * L
    assert sp.expand(e, deep=False) == M * K + M * L


def test_hints_still_reach_an_explicit_matrix():
    m = sp.Matrix([[x * (y + 1)]])
    assert sp.expand(m) == sp.Matrix([[x * y + x]])
    assert sp.expand(m, mul=False) == m
