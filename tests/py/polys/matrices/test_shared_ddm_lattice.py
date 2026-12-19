"""Dense lattice module functions and bound aliases share owned results."""

import pytest
from sympy_bela.sympy import ZZ
from sympy_bela.sympy.polys.matrices.ddm import DDM
from sympy_bela.sympy.polys.matrices.lll import ddm_lll, ddm_lll_transform


@pytest.mark.parametrize("bound", [False, True])
def test_change_of_basis_and_result_ownership(bound):
    rows = [[1, 2, 3], [4, 5, 6]]
    original = DDM(rows, (2, 3), ZZ)
    basis, change = original.lll_transform() if bound else ddm_lll_transform(original)
    assert type(basis) is type(change) is DDM
    assert change.matmul(original) == basis
    assert original == DDM(rows, (2, 3), ZZ)
    assert (original.lll() if bound else ddm_lll(original)) == basis
    basis[0][0] += 1
    assert original == DDM(rows, (2, 3), ZZ)


def test_delta_error_precedes_matrix_shape_error():
    wrong_shape = DDM([[1], [2]], (2, 1), ZZ)
    with pytest.raises(TypeError, match="PythonMPQ.*NoneType"):
        ddm_lll(wrong_shape, None)
