"""The retired feature does not become a new SymPy function."""

import sympy_bela.sympy as s


def test_integer_square_root_uses_the_sympy_interface():
    assert s.integer_nthroot(80, 2) == (8, False)
