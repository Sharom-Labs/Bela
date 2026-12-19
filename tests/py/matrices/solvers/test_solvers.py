"""Linear solves, the QR, Cholesky and LDL decompositions and the
definiteness predicates (SymPy's ``matrices/solvers.py``,
``decompositions.py`` and ``eigen.py``), compared with SymPy: the result's
class, ``srepr`` and ``str``, or the error."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Matrix([[1, 2], [3, 4]]).gauss_jordan_solve(Matrix([5, 6]))",
    "Matrix([[1, 2, 3], [2, 4, 6]]).gauss_jordan_solve(Matrix([1, 2]))",
    "Matrix([[1, 2, 3], [2, 4, 6]]).gauss_jordan_solve(Matrix([1, 2]), freevar=True)",
    "Matrix([[1, 2, 3], [2, 4, 6]]).gauss_jordan_solve(Matrix([1, 3]))",
    "Matrix([[1, 1], [1, 1]]).gauss_jordan_solve(Matrix([[1, 2], [1, 2]]))",
    "Matrix([[x, 1], [1, x]]).gauss_jordan_solve(Matrix([1, 0]))",
    "Matrix([[1, 2], [3, 4]]).solve(Matrix([5, 6]))",
    "Matrix([[1, 2], [2, 4]]).solve(Matrix([5, 6]))",
    "Matrix([[1, 2], [2, 4]]).solve(Matrix([5, 10]))",
    "Matrix([[1, 2], [3, 4]]).solve(Matrix([5, 6, 7]))",
    "Matrix([[1, 2], [3, 4]]).QRdecomposition()",
    "Matrix([[12, -51, 4], [6, 167, -68], [-4, 24, -41]]).QRdecomposition()",
    "Matrix([[1, 2], [2, 4]]).QRdecomposition()",
    "Matrix([[x, 1], [1, y]]).QRdecomposition()",
    "Matrix([[1, 0], [0, 0]]).QRdecomposition()",
    "Matrix([[1, 2], [3, 4]]).QRsolve(Matrix([5, 6]))",
    "Matrix([[2, 1], [1, 3]]).cholesky_solve(Matrix([1, 2]))",
    "Matrix([[1, 2], [3, 4]]).cholesky_solve(Matrix([1, 2]))",
    "Matrix([[2, 1], [1, 3]]).LDLsolve(Matrix([1, 2]))",
    "Matrix([[1, 2], [3, 4]]).LDLsolve(Matrix([1, 2]))",
    "Matrix([[1, 2, 3], [4, 5, 6]]).cholesky_solve(Matrix([1, 2]))",
    "Matrix([[1, 2], [3, 4], [5, 6]]).LDLsolve(Matrix([1, 2, 3]))",
    'Matrix([[1, 2], [3, 4]]).solve(Matrix([5, 6]), method="QR")',
    'Matrix([[2, 1], [1, 3]]).solve(Matrix([1, 2]), method="CH")',
    'Matrix([[2, 1], [1, 3]]).solve(Matrix([1, 2]), method="LDL")',
    'Matrix([[2, 1], [1, 3]]).inv(method="CH")',
    'Matrix([[2, 1], [1, 3]]).inv(method="LDL")',
    'Matrix([[2, 1], [1, 3]]).inv(method="QR")',
    "Matrix([[2, 1], [1, 3]]).cholesky()",
    "Matrix([[2, 1], [0, 3]]).cholesky()",
    "Matrix([[2, 1], [1, 3]]).cholesky(hermitian=False)",
    "Matrix([[1, 2, 3], [4, 5, 6]]).cholesky()",
    "Matrix([[2, 1], [1, 3]]).LDLdecomposition()",
    "Matrix([[1, 0], [1, 1]]).lower_triangular_solve(Matrix([1, 2]))",
    "Matrix([[1, 1], [0, 1]]).lower_triangular_solve(Matrix([1, 2]))",
    "Matrix([[1, 1], [0, 1]]).upper_triangular_solve(Matrix([1, 2]))",
    "Matrix([[1, 0], [1, 1]]).upper_triangular_solve(Matrix([1, 2]))",
    "Matrix([[1, 0], [1, 1]]).upper_triangular_solve(Matrix([1, 2, 3]))",
    "Matrix([[2, 0], [0, 3]]).diagonal_solve(Matrix([1, 2]))",
    "Matrix([[2, 1], [0, 3]]).diagonal_solve(Matrix([1, 2]))",
    "Matrix([[2, 1], [1, 3]]).is_positive_definite",
    "Matrix([[1, 2], [2, 1]]).is_positive_definite",
    "Matrix([[x, 1], [1, 2]]).is_positive_definite",
    "Matrix([[2, -1, 0], [-1, 2, -1], [0, -1, 2]]).is_positive_definite",
    "Matrix([[5, 4, 1], [4, 5, 1], [1, 1, 1]]).is_positive_definite",
    "Matrix([[1, 2], [3, 4]]).is_positive_definite",
    "Matrix([[1, 2, 3], [4, 5, 6]]).is_positive_definite",
    "Matrix([[1, 1], [1, 1]]).is_positive_semidefinite",
    "Matrix([[1, 2], [2, 1]]).is_positive_semidefinite",
    "Matrix([[2, 1, 1], [1, 2, 1], [1, 1, 0]]).is_positive_semidefinite",
    "Matrix([[4, 2, 2], [2, 1, 1], [2, 1, 1]]).is_positive_semidefinite",
    "Matrix([[0, 0], [0, 1]]).is_positive_semidefinite",
    "Matrix([[0, 1], [1, 0]]).is_positive_semidefinite",
    "Matrix([[x, 0], [0, 1]]).is_positive_semidefinite",
    "Matrix([[-2, 1], [1, -3]]).is_negative_definite",
    "Matrix([[-1, -1], [-1, -1]]).is_negative_semidefinite",
    "Matrix([[1, 2], [2, 1]]).is_indefinite",
    "Matrix([[2, 1], [1, 3]]).is_indefinite",
    "Matrix([[1, 2], [3, 4]]).is_indefinite",
    "Matrix([[1, 2, 3], [4, 5, 6]]).is_indefinite",
    "Matrix([[1, I], [-I, 2]]).is_positive_definite",
    "Matrix([[1, I], [-I, 2]]).cholesky()",
    "Matrix([[1, I], [-I, 2]]).cholesky_solve(Matrix([1, 1]))",
    "Matrix([[1, 2], [3, 4]]).pinv()",
    "Matrix([[1, 2], [2, 4]]).pinv()",
]


def _ns(M):
    ns = public(M)
    ns["x"], ns["y"] = M.symbols("x y")
    return ns


def describe(M, r):
    if isinstance(r, (list, tuple)):
        return [describe(M, e) for e in r]
    if getattr(r, "is_Matrix", False):
        return (type(r).__name__, M.srepr(r), str(r))
    return repr(r) if isinstance(r, (bool, int, type(None))) else M.srepr(r)


def run(M, src):
    try:
        r = eval(src, _ns(M))
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__, str(e))
    return describe(M, r)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
