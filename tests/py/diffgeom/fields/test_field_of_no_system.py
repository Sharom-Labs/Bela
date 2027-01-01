"""Printing a field whose first argument is no coordinate system."""

import pytest
from sympy_bela.sympy import symbols
from sympy_bela.sympy.diffgeom import BaseVectorField


def test_str_of_a_field_of_a_symbol():
    with pytest.raises(TypeError):
        str(BaseVectorField(symbols("x"), 2))
