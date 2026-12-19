"""Graph decompositions of matrices: rectangular input is rejected."""

import pytest
import sympy_bela.sympy as s


def test_connected_components_reject_rectangular_matrices():
    for name in ["connected_components", "connected_components_decomposition"]:
        with pytest.raises(s.NonSquareMatrixError):
            getattr(s.Matrix([[1, 2, 3]]), name)()
