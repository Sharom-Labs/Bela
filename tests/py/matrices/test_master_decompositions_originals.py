"""Unabridged matrix regressions from pinned master 33ba4758383a.

Function bodies (including every assertion) are upstream; only imports
use bela. See test_master_original_provenance.py for AST fingerprints.
"""

from sympy_bela.sympy import Matrix, S, Symbol, simplify, zeros
from sympy_bela.sympy.abc import x, y


def test_QR_symbolic_dependent_columns():
    a = Symbol("a", real=True)
    b = Symbol("b", real=True)
    k = Symbol("k", real=True)
    A = Matrix([[a, k * a], [b, k * b]])
    Q, R = A.QRdecomposition()
    assert A.rank() == 1
    assert Q.cols == A.rank()
    QQ = (Q.H * Q).applyfunc(simplify)
    assert not QQ.has(S.NaN)
    assert (Q * R - A).applyfunc(simplify) == zeros(2, 2)


def test_pinv_symbolic_vectors():
    # Issue #30759: Matrix.pinv() on symbolic row vectors introduces artificial division-by-zero singularities
    m_row = Matrix([[x, y]])
    assert m_row.pinv().subs({x: 0, y: 1}) == m_row.subs({x: 0, y: 1}).pinv()
    assert m_row.pinv().subs({x: 1, y: 0}) == m_row.subs({x: 1, y: 0}).pinv()

    m_col = Matrix([[x], [y]])
    assert m_col.pinv().subs({x: 0, y: 1}) == m_col.subs({x: 0, y: 1}).pinv()
    assert m_col.pinv().subs({x: 1, y: 0}) == m_col.subs({x: 1, y: 0}).pinv()
