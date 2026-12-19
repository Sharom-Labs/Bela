"""``ImmutableSparseMatrix`` and the sparse constructors' dict, autosizing
and block forms: against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "I([[1, 0], [0, 2]]).args",
    "I(2, 2, {(0, 0): 0.0}).args",
    "I(Matrix([[x, 0.0, 0]])).args",
    "A*A",
    "A.T",
    "A + A",
    "A.inv()",
    "A*2.0",
    "A + Matrix([[1, 1], [1, 1]])",
    "hash(A) == hash(I(A))",
    "A.func(*A.args) == A",
    "A.subs(1, 2)",
    "A.free_symbols",
    "MatAdd(A, MatrixSymbol('X', 2, 2)).args",
    "A.as_mutable()",
    "SparseMatrix([[1, 2]]).as_immutable()",
    "A.copy()",
    "A == Matrix(A)",
    "ImmutableMatrix(A)",
    "srepr(A)",
    "str(A)",
    "A[0, :]",
    "A.applyfunc(lambda e: e*2)",
    "I([[x, 0], [0, 0]]).is_zero_matrix",
    "A.todok()",
    "len({I.eye(1), I.eye(1)})",
    "I([[1, 2], [3, 4]]).adjoint()",
    "I.eye(2)",
    "I.zeros(2, 1)",
    "SparseMatrix(3, 3, {(1, 1): 1})",
    "SparseMatrix(None, {(1, 2): 5})",
    "SparseMatrix(4, 4, {(0, 0): Matrix([[1, 2], [3, 4]]), (3, 3): 5})",
    "SparseMatrix(2, 2, {(0, 0): 1, (5, 0): 2})",
    "SparseMatrix(2, 2, {(0, 0): 1}).shape",
    "SparseMatrix(2, None, {})",
    "SparseMatrix(2, 2, [1, 2, 3])",
    "SparseMatrix(2, 2, lambda i, j: i + j)",
    "SparseMatrix(2, 3, [[1], [2, 3]])",
    "SparseMatrix(2, 2, {(0, 0): 0.0})",
    "Matrix(3, 3, {(1, 1): 1})",
    "Sum(SparseMatrix([[0, 1], [x, 0]]), (x, 0, 3)).doit()",
    "Sum(Matrix([[0, 1], [x, 0]]), (x, 0, 3)).doit()",
    "A + ImmutableMatrix([[1, 0], [0, 1]])",
    "MatAdd(A, ImmutableMatrix([[1, 0], [0, 1]])).doit()",
    "Transpose(A).doit()",
    "Inverse(A).doit()",
    "MatPow(A, 2).doit()",
    "A**2",
    "julia_code(I(3, 3, {(0, 1): 2, (2, 0): x}))",
    "octave_code(I(3, 3, {(0, 1): 2, (2, 0): x}))",
    "mathematica_code(I(3, 3, {(0, 1): 2, (2, 0): x}))",
]


def run(M, src):
    x = M.Symbol("x")
    ns = {
        "I": M.ImmutableSparseMatrix,
        "A": M.ImmutableSparseMatrix([[1, 0], [0, 2]]),
        "x": x,
        "Matrix": M.Matrix,
        "SparseMatrix": M.SparseMatrix,
        "ImmutableMatrix": M.ImmutableMatrix,
        "MatAdd": M.MatAdd,
        "MatrixSymbol": M.MatrixSymbol,
        "srepr": M.srepr,
        "Sum": M.Sum,
        "Transpose": M.Transpose,
        "Inverse": M.Inverse,
        "MatPow": M.MatPow,
        "julia_code": M.julia_code,
        "octave_code": M.octave_code,
        "mathematica_code": M.mathematica_code,
    }
    try:
        v = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, M.MatrixBase):
        return type(v).__name__, v.tolist()
    return repr(v)


@pytest.mark.parametrize("src", CASES)
def test_immutable_sparse(src):
    assert run(sympy_bela, src) == run(sympy, src)
