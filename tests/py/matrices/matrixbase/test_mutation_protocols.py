"""Stateful explicit matrix mutation protocols against the pinned SymPy API."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr


@pytest.mark.parametrize("shape", [(2, 3), (0, 3), (2, 0)])
@pytest.mark.parametrize(
    "operation,args",
    [
        ("row_swap", (0, 1)),
        ("row_swap", (9, 8)),
        ("row_swap", (None, 0)),
        ("col_swap", (-1, 0)),
        ("col_swap", (None, 9)),
        ("row_mult", (0, True)),
        ("row_mult", (-1, 2)),
        ("row_mult", (9, None)),
        ("row_add", (0, 1, True)),
        ("row_add", (1, 1, 2)),
        ("row_add", (9, 0, None)),
        ("fill", (False,)),
        ("fill", (True,)),
        ("fill", ((1, 2),)),
        ("fill", ("x",)),
    ],
)
def test_mutation_state_and_errors(shape, operation, args):
    results = []
    for module in (sp, sr):
        rows, cols = shape
        matrix = module.Matrix(rows, cols, list(range(1, rows * cols + 1)))
        alias = matrix
        try:
            result = getattr(matrix, operation)(*args)
            outcome = (type(result).__name__, str(result))
        except Exception as error:  # noqa: BLE001 - differential exception data
            outcome = (type(error).__name__, str(error))
        results.append((outcome, alias.shape, list(map(str, alias))))
    assert results[0] == results[1]


@pytest.mark.parametrize("ctor", ["Matrix", "ImmutableMatrix"])
@pytest.mark.parametrize("kind", ["row", "col"])
@pytest.mark.parametrize(
    "op,args",
    [
        ("n->kn", (0, 2)),
        ("n->kn", (True, 2)),
        ("n->kn", (0, True)),
        ("n->kn", (0, False)),
        ("n<->m", (0, 1)),
        ("n<->m", (True, False)),
        ("n->n+km", (0, 2, 1)),
    ],
)
def test_elementary_operations_return_independent_results(ctor, kind, op, args):
    results = []
    for module in (sp, sr):
        matrix = getattr(module, ctor)([[1, 2, 3], [4, 5, 6]])
        try:
            out = getattr(matrix, "elementary_" + kind + "_op")(op, *args)
            outcome = (type(out).__name__, list(map(str, out)))
        except Exception as error:  # noqa: BLE001 - differential error data
            outcome = (type(error).__name__, str(error))
        results.append((outcome, list(map(str, matrix))))
    assert results[0] == results[1]


@pytest.mark.parametrize("axis", ["col", "row"])
@pytest.mark.parametrize("text", ["0.5", "1.5", "Rational(1,2)"])
def test_functional_selector_is_a_comparison_threshold(text, axis):
    results = []
    for lib in (sp, sr):
        matrix = lib.ImmutableMatrix([[1, 2, 3], [4, 5, 6]])
        results.append(str(getattr(matrix, axis + "_del")(lib.sympify(text))))
        assert matrix.cols == 3
    assert results[0] == results[1]


@pytest.mark.parametrize(
    "name",
    [
        "MutableDenseMatrix",
        "MutableSparseMatrix",
        "ImmutableDenseMatrix",
        "ImmutableSparseMatrix",
    ],
)
@pytest.mark.parametrize("index", [0, 1, -1])
@pytest.mark.parametrize("axis", ["col", "row"])
def test_mutation_or_functional_result(name, index, axis):
    results = []
    for lib in (sp, sr):
        matrix = getattr(lib, name)([[1, 2, 3], [4, 5, 6]])
        original = matrix.copy()
        alias = matrix
        result = getattr(matrix, axis + "_del")(index)
        size = "rows" if axis == "row" else "cols"
        expected = getattr(original, size) - 1
        if name.startswith("Mutable"):
            assert result is None and alias is matrix
            assert getattr(matrix, size) == expected
            assert original.shape == (2, 3)
            results.append(str(matrix))
        else:
            assert matrix == original and result is not matrix
            assert type(result) is type(matrix) and getattr(result, size) == expected
            results.append(str(result))
    assert results[0] == results[1]
