"""After `clear_cache()`, two objects of one symbol may be in one expression."""

import sympy

import sympy_bela.sympy as s
from sympy_bela._interop import to_sympy_package
from sympy_bela.sympy.core.cache import clear_cache


def test_an_expression_with_an_older_object_of_its_symbol_converts():
    older = s.cos(s.Symbol("x"))
    assert len(older.args) == 1  # the arguments' objects are kept from now on
    clear_cache()
    newer = s.sin(s.Symbol("x"))
    x = sympy.Symbol("x")
    assert to_sympy_package(newer * older) == sympy.sin(x) * sympy.cos(x)
    assert to_sympy_package(s.exp(older) + newer) == sympy.exp(
        sympy.cos(x)
    ) + sympy.sin(x)
