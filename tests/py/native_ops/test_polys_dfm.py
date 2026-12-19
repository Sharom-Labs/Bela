"""The SymPy dialect's DFM (FLINT's dense format, here over the engine's own
exact dense matrices). These tests build DFM directly, so they hold under
either ground types; only domain support for GF(p) depends on them."""

import pytest

from sympy_bela._sympy_bela import _ground_types
from sympy_bela.polys.matrices._dfm import DFM
from sympy_bela.sympy import GF, QQ, ZZ, Symbol
from sympy_bela.sympy.polys.matrices.ddm import DDM
from sympy_bela.sympy.polys.matrices.exceptions import (
    DMBadInputError,
    DMDomainError,
    DMNonInvertibleMatrixError,
    DMNonSquareMatrixError,
    DMRankError,
)
from sympy_bela.sympy.polys.matrices.sdm import SDM


def M(rows, K=ZZ):
    rows = [[K(e) for e in row] for row in rows]
    return DFM(rows, (len(rows), len(rows[0]) if rows else 0), K)


def test_dfm_init():
    A = DFM([[1, 2], [3, 4]], (2, 2), ZZ)
    assert A.shape == (2, 2) and A.domain == ZZ and A.to_list() == [[1, 2], [3, 4]]
    assert DFM([], (0, 3), QQ).shape == (0, 3)
    with pytest.raises(DMBadInputError):
        DFM([[1, 2]], (2, 2), ZZ)
    with pytest.raises(NotImplementedError):
        DFM([[1]], (1, 1), ZZ[Symbol("x")])


def test_dfm_supports_domain():
    assert DFM._supports_domain(ZZ) and DFM._supports_domain(QQ)
    assert not DFM._supports_domain(ZZ[Symbol("x")])
    # A prime field is supported only under FLINT ground types.
    assert DFM._supports_domain(GF(5)) is (_ground_types() == "flint")


def test_dfm_get_flint_func():
    flint = pytest.importorskip("flint")
    assert DFM._get_flint_func(ZZ) is flint.fmpz_mat
    assert DFM._get_flint_func(QQ) is flint.fmpq_mat


def test_dfm_str():
    assert str(M([[1, 2], [3, 4]])) == "[[1, 2], [3, 4]]"


def test_dfm_repr():
    assert repr(M([[1, 2], [3, 4]])) == "DFM([[1, 2], [3, 4]], (2, 2), ZZ)"


def test_dfm_eq():
    A = M([[1, 2], [3, 4]])
    assert A == M([[1, 2], [3, 4]])
    assert not A == M([[1, 2], [3, 5]])
    assert not A == A.convert_to(QQ)
    assert not A == A.to_ddm()


def test_dfm_ne():
    A = M([[1, 2], [3, 4]])
    assert A != M([[1, 2], [3, 5]])
    assert A != A.to_ddm()
    assert not A != M([[1, 2], [3, 4]])


def test_dfm_getitem_dunder():
    A = M([[1, 2], [3, 4]])
    assert A.rep[1, 0] == 3
    assert A[0] == [1, 2]
    with pytest.raises(ValueError):
        A.rep[2, 0]


def test_dfm_from_list():
    A = DFM.from_list([[1, 2], [3, 4]], (2, 2), ZZ)
    assert isinstance(A, DFM) and A == M([[1, 2], [3, 4]])


def test_dfm_to_list():
    A = M([[1, 2], [3, 4]])
    rows = A.to_list()
    rows[0][0] = 9
    assert A.to_list() == [[1, 2], [3, 4]]


def test_dfm_copy():
    A = M([[1, 2], [3, 4]])
    B = A.copy()
    B.setitem(0, 0, ZZ(9))
    assert A.getitem(0, 0) == 1 and isinstance(B, DFM)


def test_dfm_to_ddm():
    D = M([[1, 2], [3, 4]]).to_ddm()
    assert type(D) is DDM and D == DDM([[1, 2], [3, 4]], (2, 2), ZZ)


def test_dfm_to_sdm():
    S = M([[1, 0], [0, 4]]).to_sdm()
    assert type(S) is SDM and S == SDM({0: {0: 1}, 1: {1: 4}}, (2, 2), ZZ)


def test_dfm_to_dfm():
    A = M([[1, 2]])
    assert A.to_dfm() == A and isinstance(A.to_dfm(), DFM)


def test_dfm_to_dfm_or_ddm():
    A = M([[1, 2]])
    assert A.to_dfm_or_ddm() == A and isinstance(A.to_dfm_or_ddm(), DFM)


def test_dfm_from_ddm():
    A = DFM.from_ddm(DDM([[1, 2]], (1, 2), QQ))
    assert isinstance(A, DFM) and A.domain == QQ and A.to_list() == [[1, 2]]


def test_dfm_from_list_flat():
    assert DFM.from_list_flat([1, 2, 3, 4], (2, 2), ZZ) == M([[1, 2], [3, 4]])
    with pytest.raises(DMBadInputError):
        DFM.from_list_flat([1, 2, 3], (2, 2), ZZ)


def test_dfm_to_list_flat():
    assert M([[1, 2], [3, 4]]).to_list_flat() == [1, 2, 3, 4]


def test_dfm_to_flat_nz():
    A = M([[0, 2], [3, 0]])
    elements, data = A.to_flat_nz()
    assert sorted(elements) == [2, 3]
    assert DFM.from_flat_nz(elements, data, ZZ) == A


def test_dfm_from_flat_nz():
    A = M([[5, 0], [0, 7]])
    assert DFM.from_flat_nz(*A.to_flat_nz(), ZZ) == A


def test_dfm_to_dod():
    assert M([[1, 0], [0, 4]]).to_dod() == {0: {0: 1}, 1: {1: 4}}


def test_dfm_from_dod():
    A = DFM.from_dod({0: {1: 2}}, (2, 2), ZZ)
    assert isinstance(A, DFM) and A.to_list() == [[0, 2], [0, 0]]


def test_dfm_to_dok():
    assert M([[1, 0], [0, 4]]).to_dok() == {(0, 0): 1, (1, 1): 4}


def test_dfm_from_dok():
    A = DFM.from_dok({(1, 0): 3}, (2, 2), ZZ)
    assert isinstance(A, DFM) and A.to_list() == [[0, 0], [3, 0]]


def test_dfm_iter_values():
    assert list(M([[1, 0], [0, 4]]).iter_values()) == [1, 4]


def test_dfm_iter_items():
    assert list(M([[1, 0], [0, 4]]).iter_items()) == [((0, 0), 1), ((1, 1), 4)]


def test_dfm_convert_to():
    A = M([[1, 2]]).convert_to(QQ)
    assert isinstance(A, DFM) and A.domain == QQ
    with pytest.raises(NotImplementedError):
        M([[1, 2]]).convert_to(ZZ[Symbol("x")])


def test_dfm_getitem():
    A = M([[1, 2], [3, 4]])
    assert A.getitem(1, 0) == 3 and A.getitem(-1, -1) == 4
    with pytest.raises(IndexError):
        A.getitem(2, 0)


def test_dfm_setitem():
    A = M([[1, 2], [3, 4]])
    A.setitem(1, 1, ZZ(0))
    assert A.to_list() == [[1, 2], [3, 0]]
    with pytest.raises(IndexError):
        A.setitem(0, 5, ZZ(1))


def test_dfm_extract():
    A = M([[1, 2, 3], [4, 5, 6]])
    assert A.extract([1], [0, 2]) == M([[4, 6]])


def test_dfm_extract_slice():
    A = M([[1, 2, 3], [4, 5, 6]])
    B = A.extract_slice(slice(0, 2), slice(1, 3))
    assert isinstance(B, DFM) and B == M([[2, 3], [5, 6]])


def test_dfm_neg():
    assert M([[1, -2]]).neg() == M([[-1, 2]])


def test_dfm_dunder_neg():
    assert -M([[1, -2]]) == M([[-1, 2]])


def test_dfm_add():
    assert M([[1, 2]]).add(M([[3, 4]])) == M([[4, 6]])


def test_dfm_sub():
    assert M([[1, 2]]).sub(M([[3, 5]])) == M([[-2, -3]])


def test_dfm_mul():
    assert M([[1, 2]]).mul(ZZ(3)) == M([[3, 6]])


def test_dfm_rmul():
    assert M([[1, 2]]).rmul(ZZ(3)) == M([[3, 6]])


def test_dfm_mul_elementwise():
    assert M([[1, 2]]).mul_elementwise(M([[3, 4]])) == M([[3, 8]])


def test_dfm_matmul():
    A = M([[1, 2], [3, 4]])
    assert A.matmul(A) == M([[7, 10], [15, 22]])


def test_dfm_zeros():
    Z = DFM.zeros((2, 1), QQ)
    assert isinstance(Z, DFM) and Z.to_list() == [[0], [0]] and Z.domain == QQ


def test_dfm_ones():
    assert DFM.ones((1, 2), ZZ) == M([[1, 1]])


def test_dfm_eye():
    assert DFM.eye(2, ZZ) == M([[1, 0], [0, 1]])


def test_dfm_diag():
    assert DFM.diag([ZZ(2), ZZ(3)], ZZ) == M([[2, 0], [0, 3]])


def test_dfm_applyfunc():
    B = M([[1, 2]]).applyfunc(lambda e: e * 2, ZZ)
    assert isinstance(B, DFM) and B == M([[2, 4]])


def test_dfm_transpose():
    assert M([[1, 2, 3]]).transpose() == M([[1], [2], [3]])


def test_dfm_hstack():
    assert M([[1]]).hstack(M([[2]]), M([[3]])) == M([[1, 2, 3]])


def test_dfm_vstack():
    assert M([[1, 2]]).vstack(M([[3, 4]])) == M([[1, 2], [3, 4]])


def test_dfm_diagonal():
    assert M([[1, 2], [3, 4]]).diagonal() == [1, 4]


def test_dfm_is_upper():
    assert M([[1, 2], [0, 4]]).is_upper() and not M([[1, 0], [3, 4]]).is_upper()


def test_dfm_is_lower():
    assert M([[1, 0], [3, 4]]).is_lower() and not M([[1, 2], [0, 4]]).is_lower()


def test_dfm_is_diagonal():
    assert M([[1, 0], [0, 4]]).is_diagonal() and not M([[1, 2], [0, 4]]).is_diagonal()


def test_dfm_is_zero_matrix():
    assert DFM.zeros((2, 2), ZZ).is_zero_matrix() and not M([[0, 1]]).is_zero_matrix()


def test_dfm_nnz():
    assert M([[0, 2], [3, 0]]).nnz() == 2


def test_dfm_scc():
    assert sorted(M([[1, 0], [0, 1]]).scc()) == [[0], [1]]
    assert M([[1, 1], [1, 1]]).scc() == [[0, 1]]


def test_dfm_det():
    assert M([[1, 2], [3, 4]]).det() == -2


def test_dfm_charpoly():
    assert M([[1, 2], [3, 4]]).charpoly() == [1, -5, -2]


def test_dfm_inv():
    A = M([[1, 2], [3, 4]], QQ)
    assert A.inv().matmul(A) == DFM.eye(2, QQ)
    with pytest.raises(DMDomainError):
        M([[1, 2], [3, 4]]).inv()
    with pytest.raises(DMNonSquareMatrixError):
        M([[1, 2]], QQ).inv()
    with pytest.raises(DMNonInvertibleMatrixError):
        M([[1, 2], [2, 4]], QQ).inv()


def test_dfm_lu():
    A = M([[1, 2], [3, 4]], QQ)
    L, U, swaps = A.lu()
    assert L.matmul(U) == A and swaps == []


def test_dfm_qr():
    A = M([[1, 0], [0, 2]], QQ)
    Q, R = A.qr()
    assert Q.matmul(R) == A


def test_dfm_lu_solve():
    A = M([[1, 2], [3, 4]], QQ)
    b = M([[5], [6]], QQ)
    x = A.lu_solve(b)
    assert isinstance(x, DFM) and A.matmul(x) == b
    with pytest.raises(DMNonInvertibleMatrixError):
        M([[1, 2], [2, 4]], QQ).lu_solve(b)


def test_dfm_fflu():
    A = M([[1, 2], [3, 4]])
    P, L, D, U = A.fflu()
    assert L.is_lower() and D.is_diagonal()
    assert U == M([[1, 2], [0, -2]])


def test_dfm_nullspace():
    N = M([[1, 1], [1, 1]], QQ).nullspace()
    basis = N[0] if isinstance(N, tuple) else N
    assert M([[1, 1], [1, 1]], QQ).matmul(basis.transpose()).is_zero_matrix()


def test_dfm_nullspace_from_rref():
    R = M([[1, 1]], QQ)
    N, nonpivots = R.nullspace_from_rref([0])
    assert N == M([[-1, 1]], QQ) and nonpivots == [1]


def test_dfm_particular():
    A = M([[1, 0, 2], [0, 1, 3]], QQ)
    assert A.particular() == M([[2, 3]], QQ)


def test_dfm_lll():
    A = M([[1, 0, 0], [0, 1, 0], [100, 100, 1]])
    B = A.lll()
    # A unimodular lattice reduces to unit vectors.
    assert isinstance(B, DFM) and abs(B.det()) == 1
    assert sorted(sum(e * e for e in row) for row in B.to_list()) == [1, 1, 1]
    with pytest.raises(DMRankError):
        M([[1, 2], [2, 4]]).lll()
    with pytest.raises(DMDomainError):
        M([[1, 0]], QQ).lll()


def test_dfm_lll_transform():
    A = M([[1, 0, 0], [0, 1, 0], [100, 100, 1]])
    B, T = A.lll_transform()
    assert T.matmul(A) == B
    assert abs(T.det()) == 1
