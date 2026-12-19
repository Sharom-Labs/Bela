"""Rank-zero printing and freezing have distinct native failure paths."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("name", ["MutableDenseNDimArray", "MutableSparseNDimArray"])
def test_valueless_printing_and_freezing(name):
    for lib in (sympy, sympy_bela):
        array = getattr(lib, name)()
        for render in (str, repr, lib.sstr):
            with pytest.raises(ValueError) as error:
                render(array)
            assert str(error.value) == "Index not valid with an empty array"
        with pytest.raises(ValueError) as error:
            array.as_immutable()
        assert str(error.value) == "arrays without shape need one scalar value"


@pytest.mark.parametrize("name", ["MutableDenseNDimArray", "MutableSparseNDimArray"])
@pytest.mark.parametrize("cell", ["0", "3", "-1", "x"])
def test_scalar_printing(name, cell):
    ours = getattr(sympy_bela, name)([sympy_bela.sympify(cell)], ())
    reference = getattr(sympy, name)([sympy.sympify(cell)], ())
    for render in (str, repr):
        assert render(ours) == render(reference)
    assert sympy_bela.sstr(ours) == sympy.sstr(reference)
