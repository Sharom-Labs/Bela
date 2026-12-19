"""The kind of an explicit matrix (``RepMatrix.kind``), ``SparseMatrix``'s
list constructor and its own (structure-following) Cholesky and LDL
decompositions and solves, and sums of matrices: against SymPy."""

import contextlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

M17247 = """SparseMatrix(S('''[
    [             -3/4,       45/32 - 37*I/16,                   0,                     0],
    [-149/64 + 49*I/32, -177/128 - 1369*I/128,                   0, -2063/256 + 541*I/128],
    [                0,         9/4 + 55*I/16, 2473/256 + 137*I/64,                     0],
    [                0,                     0,                   0, -177/128 - 1369*I/128]]'''))"""

SPD = "SparseMatrix([[25, 15, -5], [15, 18, 0], [-5, 0, 11]])"
HERM = "SparseMatrix([[9, 3*I], [-3*I, 5]])"

CASES = [
    "Matrix(0, 0, []).kind",
    "Matrix([]).kind",
    "Matrix([[1, 2], [3, 4]]).kind",
    "Matrix([[x, 0], [0, 1]]).kind",
    "Matrix([[1, Matrix([[1]])]]).kind",
    "Matrix([[S.Half, 1]]).kind",
    "Matrix([[1.5, 1]]).kind",
    "SparseMatrix([[1]]).kind",
    "ImmutableMatrix([[x, y]]).kind",
    "SparseMatrix([[]]).shape",
    "SparseMatrix([[], []]).shape",
    "SparseMatrix([]).shape",
    "SparseMatrix([[1], [2, 3]])",
    "SparseMatrix([[1, 2], [3]])",
    "SparseMatrix([1, 2, 3])",
    "SparseMatrix() == SparseMatrix([[]])",
    "Matrix([[]]).shape",
    f"{M17247}.LDLsolve(eye(4))[0, 0]",
    f"{SPD}.liupc()",
    f"{SPD}.row_structure_symbolic_cholesky()",
    f"{SPD}.LDLsolve(Matrix([1, 2, 3]))",
    f"{SPD}.cholesky_solve(Matrix([1, 2, 3]))",
    f"{SPD}.solve(Matrix([1, 2, 3]))",
    f"{HERM}.cholesky()",
    f"{HERM}.LDLdecomposition()",
    f"{HERM}.cholesky(hermitian=False)",
    "SparseMatrix([[1, 0], [x, 2]]).lower_triangular_solve(Matrix([y, 1]))",
    "SparseMatrix([[1, x], [0, 2]]).upper_triangular_solve(Matrix([y, 1]))",
    "SparseMatrix([[2, 1], [1, 2]]).solve_least_squares(Matrix([1, 2]))",
    "summation(Matrix([[0, 1, 0], [-1, 0, 0], [0, 0, 0]])**n, (n, 1, 1))",
    "Sum(Matrix([[0, 1, 0], [-1, 0, 0], [0, 0, 0]])**n, (n, 1, 4)).doit()",
    "Sum(Matrix([[0, 1, 0], [-1, 0, 0], [0, 0, 0]])**n, (n, 1, 4)).doit(deep=False)",
    "Sum(Matrix([[0, 1], [1, 0]])*n, (n, 1, 3)).expand()",
    "Sum(Matrix([[0, 1], [1, 0]])*n, (n, 1, 3)).doit()",
    "Sum(B**n, (n, 1, 2)).doit(deep=False)",
]


def run(M, src):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        n=M.Symbol("n"),
        B=M.MatrixSymbol("B", 2, 2),
    )
    try:
        simp = M.matrices.utilities.dotprodsimp
        with simp(True) if "17247" in src else contextlib.nullcontext():
            v = eval(src, ns)
        if isinstance(v, (bool, tuple, list)) and not any(
            isinstance(i, M.MatrixBase)
            for i in (v if isinstance(v, (tuple, list)) else [])
        ):
            return repr(v)
        if isinstance(v, tuple):
            return repr(tuple((type(i).__name__, i.tolist()) for i in v))
        if isinstance(v, M.MatrixBase):
            return repr((type(v).__name__, v.tolist()))
        return str(v)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_sparse_and_kind(src):
    assert run(sympy_bela, src) == run(sympy, src)


def test_sparse_autosize_retains_none():
    expected = sympy_bela.SparseMatrix(2, 3, {(1, 2): 3})
    assert sympy_bela.SparseMatrix(None, {(1, 2): 3}) == expected
