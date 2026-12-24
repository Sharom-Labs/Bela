"""``DeferredVector``, ``banded`` and the CSR conversions, the sparse
listings, ``_find_reasonable_pivot_naive``, ``_matrixify`` and the
deprecated private attributes: against SymPy."""

import importlib
import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "lambdify(DeferredVector('X'), DeferredVector('X')[0] + 2)([3])",
    "_doktocsr(SparseMatrix([[1, 2, 0], [0, 0, 3], [4, 0, 5]]))",
    "_csrtodok([[5, 8, 3, 6], [0, 1, 2, 1], [0, 0, 2, 3, 4], [4, 3]])",
    "SparseMatrix(((1, 2), (0, 4))).col_list()",
    "SparseMatrix(((1, 2), (0, 4))).CL",
    "SparseMatrix(((1, 2), (0, 4))).nnz()",
    "SparseMatrix([[1, 2]]).scalar_multiply(3)",
    "SparseMatrix([[1, 2]]).as_mutable()",
    "ImmutableSparseMatrix([[1, 2]]).as_mutable()",
    "pivot([x, cos(x)**2 + sin(x)**2, S.Half])",
    "pivot([x, cos(x)**2 + sin(x)**2 + x, cos(x)**2 + sin(x)**2], simpfunc=simplify)",
    "pivot([S.Zero, S.Zero])",
    "pivot([x, y])",
]


def run(M, src):
    det = importlib.import_module(f"{M.__name__}.matrices.determinant")
    st = importlib.import_module(f"{M.__name__}.matrices.sparsetools")
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        DeferredVector=M.matrices.matrixbase.DeferredVector,
        _doktocsr=st._doktocsr,
        _csrtodok=st._csrtodok,
        pivot=det._find_reasonable_pivot_naive,
    )
    with warnings.catch_warnings(record=True) as w:
        warnings.simplefilter("always")
        try:
            v = eval(src, ns)
        except Exception as e:  # noqa: BLE001 - compare the error
            return f"ERR {type(e).__name__}"
    kinds = sorted({type(i.message).__name__ for i in w})
    if isinstance(v, M.MatrixBase):
        return type(v).__name__, v.tolist(), kinds
    return repr(v), kinds


@pytest.mark.parametrize("src", CASES)
def test_matrix_api_misc(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("shape", ["ordinary", "floatzero", "emptyrows", "emptycols"])
@pytest.mark.parametrize("kind", ["Matrix", "ImmutableMatrix", "SparseMatrix"])
def test_print_nonzero_stdout_matches_reference(capfd, shape, kind):
    def matrix(lib):
        cls = getattr(lib, kind)
        if shape == "emptyrows":
            return cls(0, 3, [])
        if shape == "emptycols":
            return cls(3, 0, [])
        if shape == "floatzero":
            return cls([[lib.Float(0), 0], [lib.Symbol("x"), 1]])
        return cls([[0, 1], [2, 0]])

    matrix(sympy).print_nonzero("ab")
    expected = capfd.readouterr().out
    assert matrix(sympy_bela).print_nonzero("ab") is None
    assert capfd.readouterr().out == expected


def test_a_matrix_of_impossible_size_is_an_error():
    from sympy_bela.sympy import Identity, Matrix, OneMatrix, SparseMatrix, eye, zeros

    for size in (2**32, 2**33, 2**40):
        for build in (
            lambda n: SparseMatrix(n, n, {(0, 0): 1}),
            lambda n: SparseMatrix.zeros(n, n),
            lambda n: zeros(n, n),
            eye,
            lambda n: Matrix(n, n, lambda i, j: 0),
            lambda n: Identity(n).as_explicit(),
            lambda n: OneMatrix(n, n).as_explicit(),
        ):
            with pytest.raises(OverflowError):
                build(size)
    assert zeros(0, 2**40).shape == (0, 2**40)
