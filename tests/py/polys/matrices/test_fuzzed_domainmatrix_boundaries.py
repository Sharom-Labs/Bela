"""Matrix shapes and dictionary indices from the polynomial hunt."""

import pytest
from sympy_bela.sympy import ZZ, Symbol
from sympy_bela.sympy.polys.matrices import DomainMatrix
from sympy_bela.sympy.polys.matrices.ddm import DDM
from sympy_bela.sympy.polys.matrices.exceptions import DMBadInputError
from sympy_bela.sympy.polys.matrices.sdm import SDM


@pytest.mark.parametrize(
    "constructor, shape, message",
    [
        (DDM.eye, -1, "Inconsistent row-list/shape"),
        (DDM.zeros, (-2, 3), "Inconsistent row-list/shape"),
        (DomainMatrix.ones, (-1, 2), "Inconsistent row-list/shape"),
        (
            lambda shape, domain: SDM.from_list_flat([1, 2, 0, 3], shape, domain),
            (2, -1),
            "Inconsistent flat-list shape",
        ),
    ],
)
def test_matrix_constructors_reject_negative_dimensions(constructor, shape, message):
    with pytest.raises(DMBadInputError, match=message):
        constructor(shape, ZZ)


def test_matrix_constructors_check_wide_shapes_and_indices():
    x = Symbol("x")
    with pytest.raises(AssertionError):
        DomainMatrix.from_list_sympy(50 * 10**18, 2, [[x, 1]])
    matrix = DomainMatrix.zeros((2, 2), ZZ)
    with pytest.raises(DMBadInputError, match="Row out of range"):
        matrix.from_flat_nz([5, 6], (((2**63, 0), (1, 0)), (2, 2)), ZZ)
    with pytest.raises(IndexError, match="index out of range"):
        SDM({0: {1: 2}}, (2, 2), ZZ).getitem(50 * 10**18, 1)
    assert SDM({0: {1: 2}}, (2, 2), ZZ).getitem(0, -1) == 2


def test_dense_dictionary_constructors_report_list_index_errors():
    with pytest.raises(IndexError, match="list index out of range"):
        DDM.from_dok({(0, 0): 1, (1, 1): 2}, (1, 2), ZZ)
    with pytest.raises(IndexError, match="list assignment index out of range"):
        DDM.from_dod({0: {0: 1}, 1: {1: 2}}, (2, 1), ZZ)
    assert DDM.from_dod({0: {0: 1}}, (2, 1), ZZ).to_list() == [[1], [0]]
