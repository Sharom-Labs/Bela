"""Exact witnesses for compatible zero pivots in symmetric decompositions."""

import pytest
import sympy as ref
import sympy_bela.sympy as s


@pytest.mark.parametrize("method", ["cholesky", "LDLdecomposition"])
@pytest.mark.parametrize("rows", [[[0, 0], [0, 1]], [[1, 1, 1], [1, 1, 1], [1, 1, 4]]])
def test_symmetric_decomposition_after_compatible_zero_pivot(method, rows):
    a = s.Matrix(rows)
    output = getattr(a, method)(hermitian=False)
    l, d = output if method == "LDLdecomposition" else (output, s.eye(a.rows))
    assert l.is_lower and d.is_diagonal()
    assert l * d * l.T == a
    baseline = getattr(ref.Matrix(rows), method)(hermitian=False)
    parts = baseline if isinstance(baseline, tuple) else (baseline,)
    assert any(ref.nan in part for part in parts)


@pytest.mark.parametrize("method", ["cholesky", "LDLdecomposition"])
def test_symmetric_decomposition_rejects_incompatible_zero_pivot(method):
    a = s.Matrix([[0, 1], [1, 0]])
    # A scalar first pivot forces the reconstructed first column to be zero.
    with pytest.raises(ValueError, match="zero pivot with a nonzero residual"):
        getattr(a, method)(hermitian=False)


@pytest.mark.parametrize("method", ["cholesky", "LDLdecomposition"])
def test_sparse_fill_after_zero_pivot(method):
    rows = [[1, 1, 1], [1, 1, 1], [1, 1, 4]]
    a = s.SparseMatrix(rows)
    out = getattr(a, method)(hermitian=False)
    l, d = out if method == "LDLdecomposition" else (out, s.eye(3))
    assert l * d * l.T == a
    with pytest.raises(ValueError, match="zero pivot with a nonzero residual"):
        getattr(s.SparseMatrix([[0, 1], [1, 0]]), method)(hermitian=False)
