"""dom_eigenvects_to_sympy: constructor callback, options error and structural input."""

import pytest
from sympy_bela.sympy import QQ, Matrix
from sympy_bela.sympy.polys.matrices import DomainMatrix
from sympy_bela.sympy.polys.matrices.eigen import dom_eigenvects_to_sympy


def rational_input():
    return [(QQ, QQ(2), 1, DomainMatrix([[QQ(1)]], (1, 1), QQ))]


def test_rational_columns_use_the_supplied_constructor():
    def constructor(column):
        return ("column", tuple(column))

    result = dom_eigenvects_to_sympy(rational_input(), [], constructor)
    assert result == [(2, 1, [("column", (1,))])]


def test_options_are_rejected():
    with pytest.raises(NotImplementedError) as caught:
        dom_eigenvects_to_sympy(rational_input(), [], Matrix, extension=True)
    assert str(caught.value) == "dom_eigenvects_to_sympy with options for roots"


def test_structural_domain_matrix_input_is_still_supported():
    class MatrixView:
        def __init__(self, rep):
            self.rep = rep

    basis = DomainMatrix([[QQ(1)]], (1, 1), QQ)
    values = [(QQ, QQ(2), 1, MatrixView(basis.rep))]
    assert dom_eigenvects_to_sympy(values, [], Matrix) == [(2, 1, [Matrix([1])])]
