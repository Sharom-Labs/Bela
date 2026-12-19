"""Indexing and assignment of explicit matrices and the module-level
builders of SymPy's ``matrices/dense.py`` (``hessian``, ``wronskian``,
``casoratian``, ``rot_givens``), compared with SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "A[0, 1]",
    "A[-1, -1]",
    "A[1]",
    "A[-1]",
    "A[5]",
    "A[6]",
    "A[-7]",
    "A[:, 1]",
    "A[0, :]",
    "A[1:, :2]",
    "A[::-1, :]",
    "A[[0, 1], [2, 0]]",
    "A[[True, False], :]",
    "A[0, [True, False, True]]",
    "A[2, 0]",
    "A[0, 3]",
    "A[0, -4]",
    "A[:3]",
    "A[::2]",
    "A[x, 0]",
    "A[0, x]",
    "A[x, y]",
    "A[1.5, 0]",
    "A[0, 1, 2]",
    "A[(0,)]",
    "A[S(1), S(2)]",
    "A.extract([0, 1], [1])",
    "A.extract([0, -1], [2, 0, 1])",
    "A.extract([5], [0])",
    "A.extract(0, [0])",
    "A.extract([True, True], [False, True, True])",
    "A.key2ij((0, 1))",
    "A.key2ij((-1, slice(None)))",
    "A.key2ij(4)",
    "A.key2ij(slice(1, 3))",
    "A.key2ij((0, 1, 2))",
    "A.key2bounds((slice(None), 1))",
    "A.key2bounds((0, slice(1, None)))",
    "A.key2bounds((slice(None, None, -1), 0))",
    "Matrix(0, 3, [])[:, 1]",
    "Matrix(0, 0, [])[0]",
    "Matrix(0, 0, [])[:]",
    "ImmutableMatrix([[1, 2], [3, 4]])[0, 1]",
    "ImmutableMatrix([[1, 2], [3, 4]])[:, 0]",
    "ImmutableMatrix([[1, 2], [3, 4]])[x, 0]",
    "ImmutableMatrix([[1, 2], [3, 4]])[3]",
    "hessian(x**2*y + y**3, [x, y])",
    "hessian(x**2*y + y**3, Matrix([x, y]))",
    "hessian(x**2*y + y**3, Matrix([[x, y]]))",
    "hessian(x*y, [x, y], [x + y])",
    "hessian(x*y, [])",
    "hessian(x*y, Matrix([[x, y], [x, y]]))",
    "hessian(x*y, x)",
    "wronskian([sin(x), cos(x)], x)",
    'wronskian([exp(x), exp(2*x), x], x, method="berkowitz")',
    'wronskian([x, x**2], x, method="Bareis")',
    'wronskian([x, x**2], x, method="bogus")',
    "casoratian([3**n, 2**n], n)",
    "casoratian([3**n, 2**n], n, zero=False)",
    "rot_givens(1, 0, x)",
    "rot_givens(0, 2, x, dim=4)",
    "rot_givens(0, 0, x)",
    "rot_givens(0, 5, x)",
    "rot_givens(0, 1, x, dim=1)",
    "rot_givens(0, 1.0, x)",
    "rot_axis1(x)",
    "rot_axis2(x)",
    "rot_axis3(x)",
    "rot_ccw_axis1(x)",
    "rot_ccw_axis2(x)",
    "rot_ccw_axis3(x)",
    'Matrix([[1, 2], [3, 4]]).det(method="BERKOWITZ")',
    'Matrix([[1, 2], [3, 4]]).det(method="Nope")',
]

ASSIGNMENTS = [
    "m[0, 0] = x",
    "m[1, 2] = 0.0",
    "m[-1, -1] = 7",
    "m[4] = y",
    "m[1, :] = M.Matrix([[x, 0, 1]])",
    "m[:, 2] = [7, 8]",
    "m[:, 0] = M.Matrix([1, 2])",
    "m[0, 0] = M.Matrix([[9, 8]])",
    "m[0, 1] = [[5, 6]]",
    "m[1:, 1:] = M.Matrix([[1, 2]])",
    "m[:, :] = M.zeros(2, 3)",
    "m[:, 1] = M.Matrix([1, 2, 3])",
    "m[0, 0] = [1, 2, 3, 4]",
    "m[0, :] = x",
    "m[5, 0] = 1",
    "m[0, 0] = 'a'",
    "m[0, 0] = [[1, 2], [3, 4]]",
    "m[0:2] = M.Matrix([[1, 2]])",
    "m[(0, 1)] = S(3)",
    "m[0, 0] = M.ImmutableMatrix([[1]])",
    "m.copyin_matrix((slice(0, 1), slice(0, 2)), M.Matrix([[x, y]]))",
    "m.copyin_list((slice(0, 2), 0), [5, 6])",
    "m.copyin_list((slice(0, 2), 0), 5)",
    "m[::-1, 0] = M.Matrix([1, 2])",
    "m.row_op(0, lambda v, j: v + j)",
    "m.col_op(1, lambda v, i: v * i)",
    "m.zip_row_op(0, 1, lambda v, u: v - u)",
    "m.row_mult(0, x)",
    "m.row_add(0, 1, 2)",
]


def _ns(M):
    ns = public(M)
    ns["x"], ns["y"] = M.symbols("x y")
    ns["n"] = M.Symbol("n")
    ns["A"] = M.Matrix([[1, 2, 3], [4, 5, 6]])
    ns["M"] = M
    return ns


def describe(M, r):
    if isinstance(r, (list, tuple)):
        return [describe(M, e) for e in r]
    if getattr(r, "is_Matrix", False):
        return (type(r).__name__, M.srepr(r))
    return repr(r) if isinstance(r, (bool, int, type(None))) else M.srepr(r)


def run(M, src):
    try:
        r = eval(src, _ns(M))
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__, str(e))
    return describe(M, r)


def assign(M, stmt):
    ns = _ns(M)
    ns["m"] = M.Matrix([[1, 2, 3], [4, 5, 6]])
    try:
        exec(stmt, ns)  # noqa: S102 - the assignment under test
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__, str(e))
    return M.srepr(ns["m"])


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("stmt", ASSIGNMENTS)
def test_assignment_same_as_sympy(stmt):
    assert assign(sympy_bela, stmt) == assign(sympy, stmt)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
@pytest.mark.parametrize(
    "kind", ["MutableDenseMatrix", "ImmutableDenseMatrix", "ImmutableSparseMatrix"]
)
def test_as_mutable_returns_a_fresh_dense_mutable_matrix(lib, kind):
    module = importlib.import_module(lib.__name__ + ".matrices.dense")
    matrix = getattr(lib, kind)([[1, 2], [3, 4]])
    result = module.DenseMatrix.as_mutable(matrix)
    assert type(result) is lib.MutableDenseMatrix
    assert result is not matrix
    result[0, 0] = 10
    assert matrix[0, 0] == 1


@pytest.mark.parametrize("method", ["row", "col"])
def test_row_col_accept_index_objects_and_slices(method):
    matrix = sympy_bela.Matrix([[1, 2], [3, 4]])

    class Index:
        def __index__(self):
            return -1

    assert getattr(matrix, method)(Index()) == getattr(matrix, method)(1)
    assert getattr(matrix, method)(slice(None, None, -1)) == (
        matrix[::-1, :] if method == "row" else matrix[:, ::-1]
    )
