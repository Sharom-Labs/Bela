"""Nominal polynomial, extension and ring ownership in shared algorithms."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.polys.fglmtools import matrix_fglm
from sympy_bela.sympy.polys.matrices import DM
from sympy_bela.sympy.polys.matrices.eigen import dom_eigenvects
from sympy_bela.sympy.polys.orderings import grlex
from sympy_bela.sympy.polys.rings import ring


def test_algebraic_eigenvector_metadata_and_stable_default():
    matrix = DM([[0, -1], [1, 0]], s.QQ)
    rational, algebraic = dom_eigenvects(matrix)
    assert rational == []
    field, polynomial, multiplicity, basis = algebraic[0]
    assert type(polynomial) is s.Poly
    assert polynomial.gens[0].is_Dummy
    assert basis.domain is field
    assert multiplicity == 1
    _, again = dom_eigenvects(matrix)
    assert again[0][1].gens[0] is polynomial.gens[0]


def test_eigenvectors_preserve_matrix_exception_type():
    from sympy_bela.sympy.polys.matrices.exceptions import DMNotAField

    with pytest.raises(DMNotAField, match="Cannot normalize"):
        dom_eigenvects(DM([[1, 0], [0, 2]], s.ZZ))


def test_fglm_result_ring_and_inputs_are_independent():
    parent, x, y = ring("x,y", s.QQ)
    original = [x - y**2, y**3 - 1]
    result = matrix_fglm(original, parent, grlex)
    assert all(element.ring.order == grlex for element in result)
    assert original == [x - y**2, y**3 - 1]
    assert result
