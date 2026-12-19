"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception, through the catalog runner."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from _native_case_types import SM, E, M

from just.capi.gen_capi_native_tests import call

CASES = [
    # A cycle through max_index (one past the end) fails at its first use.
    ("MatrixBase.permute_cols", [M("((1, 2, 3), (4, 5, 6))"), E("[[0, 3]]")], {}),
    ("MatrixBase.permute_rows", [M("((1, 2, 3), (4, 5, 6))"), E("[0, 2, 1]")], {}),
    # Block and product rules read `expr.arg` and `mul.as_coeff_matrices()`.
    ("blockinverse_1x1", [E("0")], {}),
    ("bc_inverse", [E("-1")], {}),
    ("combine_powers", [E("-y")], {}),
    # inverse_QR's QRsolve passes the rows through expand_mul.
    ("MatrixBase.inverse_QR", [M("((1, 2), (3, 4))")], {}),
    # ... also for a sparse matrix: an ImmutableSparseMatrix.
    ("MatrixBase.inverse_QR", [SM("((1, 2), (3, 4))")], {}),
    # get_diag_blocks slices as Python does: a non-square matrix (was a
    # panic past the end).
    (
        "MatrixBase.get_diag_blocks",
        [M("((1, 0, 0), (1, 0, 0), (0, 2, 3), (0, 4, 5))")],
        {},
    ),
    ("MatrixBase.get_diag_blocks", [M("((1, 0, 0, 0), (0, 2, 0, 0))")], {}),
    ("MatrixBase.get_diag_blocks", [M("((1, 0), (0, 2), (0, 0))")], {}),
    ("MatrixBase.get_diag_blocks", [M("((1, 0, 0), (0, 2, 3), (0, 4, 5))")], {}),
    # dual reads M[0, k] for k < rows: IndexError for a tall matrix.
    ("MatrixBase.dual", [M("((0, 1), (-1, -2), (-1, 0))")], {}),
    ("MatrixBase.dual", [M("((0, 1, 2), (-1, 0, 3))")], {}),
]


def test_sparse_inverse_qr_is_immutable_sparse():
    for lib in (sympy, sympy_bela):
        r = lib.SparseMatrix([[1, 2], [3, 4]]).inverse_QR()
        assert type(r).__name__ == "ImmutableSparseMatrix"
        r = lib.ImmutableSparseMatrix([[1, 2], [3, 4]]).inverse_QR()
        assert type(r).__name__ == "ImmutableSparseMatrix"


def test_matrix_symbol_with_an_expression_name():
    # SymPy's printer reads `expr.name` (was a panic).
    for lib in (sympy, sympy_bela):
        p = lib.Symbol("p")
        m = lib.MatrixSymbol(lib.log(p) + lib.exp(p), 2, 2)
        with pytest.raises(AttributeError):
            str(m)


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding(op, args, kwargs):
    assert call(sympy_bela, op, args, kwargs) == call(sympy, op, args, kwargs)


@pytest.mark.parametrize(
    "src",
    [
        "1/ImmutableMatrix([[1, 0], [0, 1]])",
        "x/ImmutableMatrix([[1, 0], [0, 1]])",
        "1.5/ImmutableMatrix([[1]])",
        "x/ImmutableSparseMatrix([[1]])",
        "ImmutableMatrix([[1]]).__rtruediv__(2)",
        "1/Matrix([[1, 0], [0, 1]])",
        "Matrix([[1, 0], [0, 1]])/Matrix([[1, 0], [0, 1]])",
        "x/MatrixSymbol('A', 2, 2)",
        "ImmutableMatrix([[2]])/2",
    ],
)
def test_scalar_over_immutable_matrix(src):
    # The immutable matrices are MatrixExprs: MatrixExpr.__rtruediv__ raises
    # NotImplementedError (bela: TypeError from returning NotImplemented).
    def run(lib):
        try:
            return lib.srepr(eval(src, {**vars(lib), "x": lib.Symbol("x")}))
        except Exception as e:  # noqa: BLE001 - the exception class is the outcome
            return type(e).__name__

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "src",
    [
        # Inverse(explicit).doit() is `_eval_inverse`: dense GE, sparse
        # LDL, not the default DM inverse, which floats every entry of a
        # matrix holding a Float.
        "Inverse(ImmutableMatrix([[Float(2.0), 0], [0, 1]])).doit()",
        "-Inverse(ImmutableMatrix([[Float(2.0), 0], [0, 1]]))",
        "Inverse(ImmutableMatrix([[Float(2.0), 0], [0, 1]]))*ImmutableMatrix([[1, 0], [0, 1]])",
        "Inverse(ImmutableMatrix([[1, 2], [3, 4]])).doit()",
        "Inverse(ImmutableSparseMatrix([[Float(2.0), 0], [0, 1]])).doit()",
        "Inverse(ImmutableSparseMatrix([[2, 1], [1, 3]])).doit()",
        "Inverse(ImmutableMatrix([[Symbol('a'), 1], [0, 1]])).doit()",
    ],
)
def test_pass6_explicit_inverse_doit(src):
    def run(lib):
        try:
            return lib.srepr(eval(src, vars(lib)))
        except Exception as e:  # noqa: BLE001 - the exception is the outcome
            return (type(e).__name__, str(e))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "src", ["((1, 1), (0, sin(4)))", "((1, 2), (3, 4))", "((x, 1), (0, x + 1))"]
)
@pytest.mark.parametrize("kwargs", [{}, {"simplify": False}])
def test_pass7_log_cancels_its_steps(src, kwargs):
    # `simplify=cancel` cancels the matrix, P.inv() and the result.
    assert call(sympy_bela, "MatrixBase.log", [M(src)], kwargs) == call(
        sympy, "MatrixBase.log", [M(src)], kwargs
    )


@pytest.mark.parametrize("src", ["pi", "x", "MatrixSymbol('A', 2, 2)"])
def test_pass10_bc_unpack_of_a_non_block_matrix(src):
    # `expr.blockshape` (was a panic).
    def run(lib):
        from importlib import import_module

        bm = import_module(f"{lib.__name__}.matrices.expressions.blockmatrix")
        try:
            return repr(bm.bc_unpack(eval(src, vars(lib) | {"x": lib.Symbol("x")})))
        except Exception as e:  # noqa: BLE001 - the exception is the contract
            return type(e).__name__, str(e)

    assert run(sympy_bela) == run(sympy)
