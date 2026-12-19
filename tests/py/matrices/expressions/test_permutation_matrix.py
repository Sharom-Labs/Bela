"""``PermutationMatrix``, ``MatrixPermute`` and the graph decompositions
of a matrix: against SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "PermutationMatrix((0, 1, 2))",
    "str(PermutationMatrix(Permutation(1, 2)))",
    "latex(PermutationMatrix(Permutation(1, 2)))",
    "PermutationMatrix(Permutation([1, 0]))*MatrixSymbol('A', 2, 2)",
    "PermutationMatrix(Permutation([0, 2, 1])).shape",
    "PermutationMatrix(Permutation(0, 1, 2)).T",
    "PermutationMatrix(Permutation([0, 1, 2])).doit()",
    "PermutationMatrix(Permutation([1, 0, 3, 2, 4])).rewrite(BlockDiagMatrix)",
    "PermutationMatrix(Permutation([2, 0, 1, 4, 3, 5])).rewrite(BlockDiagMatrix)",
    "PermutationMatrix(Permutation([1, 2, 0]))*Matrix([[0, 1, 2], [3, 4, 5], [6, 7, 8]])",
    "(PermutationMatrix(Permutation([1, 2, 0]))*Matrix([[0, 1, 2], [3, 4, 5], [6, 7, 8]])).as_explicit()",
    "MatrixPermute(A, Permutation([1, 0]), 1).as_explicit()",
    "MatrixPermute(A, Permutation([1, 0]), 0).as_explicit()",
    "MatrixPermute(A, Permutation([1, 0])).doit()",
    "MatrixPermute(Identity(3), Permutation([1, 2, 0])).doit()",
    "MatrixPermute(Identity(3), Permutation([1, 2, 0]), 1).doit()",
    "MatrixPermute(MatrixPermute(A, Permutation([1, 0])), Permutation([1, 0])).doit()",
    "MatrixPermute(A, Permutation([1, 0]), 0).rewrite(MatMul)",
    "MatrixPermute(A, Permutation([1, 0]), 2)",
    "MatrixPermute(A, Permutation([0, 2, 1]), 0)",
    "Matrix([[1, 0, 2], [0, 3, 0], [4, 0, 5]]).connected_components()",
    "Matrix([[1, 0, 2], [0, 3, 0], [4, 0, 5]]).connected_components_decomposition()",
    "Matrix([[1, 1, 0], [0, 3, 0], [4, 0, 5]]).strongly_connected_components_decomposition()",
    "Matrix([[1, 1, 0], [0, 3, 0], [4, 0, 5]]).strongly_connected_components_decomposition(lower=False)",
]


def run(M, src):
    ns = public(M)
    pm = importlib.import_module(f"{M.__name__}.matrices.expressions.permutation")
    ns.update(
        PermutationMatrix=pm.PermutationMatrix,
        MatrixPermute=pm.MatrixPermute,
        Permutation=importlib.import_module(f"{M.__name__}.combinatorics").Permutation,
        A=M.MatrixSymbol("A", 2, 3),
    )
    try:
        v = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, (str, bool, list)):
        return repr(v)
    if isinstance(v, tuple) and not isinstance(v, M.Basic):
        return tuple(M.srepr(x) if isinstance(x, M.Basic) else repr(x) for x in v)
    return M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_permutation_matrix(src):
    assert run(sympy_bela, src) == run(sympy, src)
