"""The deprecated matrix mixins (``sympy.matrices.common`` and
``sympy.matrices.matrices``), the
``Matrix`` normal forms and ``randMatrix``: against SymPy."""

import importlib
import random
import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

MIXIN_CASES = [
    "S(2, 2, [1, 3, 2, 4]).vec()",
    "S(2, 3, lambda i, j: i + j).T",
    "S([[1, 2], [3, 4]])[1, :]",
    "list(S(2, 2, [1, 2, 3, 4]))",
    "S(2, 2, [1, 2, 3, 4]) == Matrix([[1, 2], [3, 4]])",
    "S(2, 2, [1, 2, 3, 4]).row_join(S(2, 1, [5, 6]))",
    "S(2, 2, [1, 2, 3, 4]).det()",
    "S(2, 2, [1, 2, 3, 4]).rref()",
    "S(3, 3, [1, 2, 3, 4, 5, 6, 7, 8, 9]).nullspace()",
    "S(2, 2, [1, 2, 3, 4]) * S(2, 2, [0, 1, 1, 0])",
    "S.eye(3)",
    "type(S.eye(2)).__name__",
    "type(S(2, 2, [1, 2, 3, 4]).T).__name__",
    "str(S(1, 2, [x, 1]))",
    "_MinimalMatrix(2, 3, [1, 2, 3, 4, 5, 6])[2]",
    "list(_MinimalMatrix(2, 3, [1, 2, 3, 4, 5, 6])[:, 1])",
    "_MinimalMatrix([[1, 2], [3, 4]]) == _MinimalMatrix(2, 2, [1, 2, 3, 4])",
    "repr(_MinimalMatrix(1, 2, [x, 1]))",
    "isinstance(Matrix([1]), MatrixCommon)",
    "isinstance(ImmutableMatrix([1]), MatrixEigen)",
    "isinstance((), MatrixShaping)",
]


def _run_mixin(M, src):
    common = importlib.import_module(f"{M.__name__}.matrices.common")
    mats = importlib.import_module(f"{M.__name__}.matrices.matrices")
    with warnings.catch_warnings(record=True) as w:
        warnings.simplefilter("always")

        class S(common._MinimalMatrix, common._CastableMatrix, mats.MatrixEigen):
            pass

    assert [type(i.message).__name__ for i in w] == ["SymPyDeprecationWarning"]
    ns = {
        "S": S,
        "x": M.Symbol("x"),
        "Matrix": M.Matrix,
        "ImmutableMatrix": M.ImmutableMatrix,
        "_MinimalMatrix": common._MinimalMatrix,
        "MatrixCommon": common.MatrixCommon,
        "MatrixShaping": common.MatrixShaping,
        "MatrixEigen": mats.MatrixEigen,
    }
    with warnings.catch_warnings(record=True) as w:
        warnings.simplefilter("always")
        try:
            v = eval(src, ns)
        except Exception as e:  # noqa: BLE001 - compare the error
            return f"ERR {type(e).__name__}"
    kinds = sorted({type(i.message).__name__ for i in w})
    if hasattr(v, "tolist"):
        v = v.tolist()
    return repr(v), kinds


@pytest.mark.parametrize("src", MIXIN_CASES)
def test_deprecated_mixins(src):
    assert _run_mixin(sympy_bela, src) == _run_mixin(sympy, src)


NORMAL_CASES = [
    "smith_normal_form(Matrix([[12, 6, 4, 8], [3, 9, 6, 12], [2, 16, 14, 28]]))",
    "smith_normal_decomp(Matrix([[12, 6, 4], [3, 9, 6], [2, 16, 14]]))",
    "smith_normal_form(Matrix([[2, 4]]), domain=QQ)",
    "is_smith_normal_form(Matrix([[1, 0], [0, 2]]))",
    "invariant_factors(Matrix([[12, 6, 4], [3, 9, 6], [2, 16, 14]]))",
    "randMatrix(3, 4, prng=random.Random(1))",
    "randMatrix(3, min=-5, max=5, symmetric=True, prng=random.Random(2))",
    "randMatrix(4, 4, max=5, percent=50, prng=random.Random(0))",
    "randMatrix(2, 3, symmetric=True)",
]


def _run_normal(M, src):
    nf = importlib.import_module(f"{M.__name__}.matrices.normalforms")
    names = (
        "smith_normal_form",
        "smith_normal_decomp",
        "is_smith_normal_form",
        "invariant_factors",
        "hermite_normal_form",
    )
    ns = {name: getattr(nf, name) for name in names}
    ns.update(
        Matrix=M.Matrix,
        QQ=M.QQ,
        randMatrix=importlib.import_module(f"{M.__name__}.matrices").randMatrix,
        random=random,
    )
    try:
        v = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    return M.srepr(v) if not isinstance(v, bool) else repr(v)


@pytest.mark.parametrize("src", NORMAL_CASES)
def test_normal_forms_and_randmatrix(src):
    assert _run_normal(sympy_bela, src) == _run_normal(sympy, src)
