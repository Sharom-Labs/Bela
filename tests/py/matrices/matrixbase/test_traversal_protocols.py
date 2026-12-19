"""Eager traversal snapshots and immutable nonzero iterator classes."""

import importlib

import pytest
import sympy as sp
import sympy_bela.sympy as sr


@pytest.mark.parametrize(
    "ctor",
    [
        "MutableDenseMatrix",
        "ImmutableDenseMatrix",
        "MutableSparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
@pytest.mark.parametrize(
    "data", [[], [[0, 2], [3, 0]], [[0, "x"], ["x", 1]], [["1/2", 0]], [["0.0", "1.5"]]]
)
def test_values_and_todok_have_typed_coordinates_and_owned_snapshots(ctor, data):
    results = []
    for module in (sp, sr):
        matrix = getattr(module, ctor)(
            [[module.sympify(v) for v in row] for row in data]
        )
        values = matrix.values()
        dok = matrix.todok()
        result = (
            list(map(str, values)),
            [(key, str(value)) for key, value in dok.items()],
        )
        assert all(type(i) is int and type(j) is int for i, j in dok)
        if ctor.startswith("Mutable") and matrix:
            matrix.fill(0)
            assert (
                list(map(str, values)),
                [(key, str(value)) for key, value in dok.items()],
            ) == result
        results.append(result)
    assert results[0] == results[1]


@pytest.mark.parametrize("ctor", ["ImmutableDenseMatrix", "ImmutableSparseMatrix"])
@pytest.mark.parametrize(
    "data", [[], [[0, 2], [3, 0]], [[0, "x"], ["x", 1]], [["1/2", 0]], [["0.0", "1.5"]]]
)
@pytest.mark.parametrize("name", ["iter_values", "iter_items"])
def test_immutable_iterator_kind_and_lifetime(ctor, data, name):
    results = []
    for module in (sp, sr):
        matrix = getattr(module, ctor)(
            [[module.sympify(v) for v in row] for row in data]
        )
        iterator = getattr(matrix, name)()
        del matrix
        assert iter(iterator) is iterator
        values = list(iterator)
        assert list(iterator) == []
        formatted = (
            list(map(str, values))
            if name == "iter_values"
            else [(key, str(value)) for key, value in values]
        )
        results.append((type(iterator).__name__, formatted))
    assert results[0] == results[1]


@pytest.mark.parametrize(
    "ctor",
    [
        "MutableDenseMatrix",
        "ImmutableDenseMatrix",
        "MutableSparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
@pytest.mark.parametrize("method", ["conjugate", "adjoint"])
@pytest.mark.parametrize("value", ["True", "False", "0.0"])
def test_scalar_transform_cell_protocols(ctor, method, value):
    results = []
    for module in (sp, sr):
        cell = {"True": module.S.true, "False": module.S.false}.get(value)
        if cell is None:
            cell = module.sympify(value)
        matrix = getattr(module, ctor)([[cell]])
        try:
            result = getattr(matrix, method)()
            results.append((str(result), list(map(str, result.values()))))
        except Exception as error:  # noqa: BLE001 - oracle exception data
            results.append((type(error).__name__, str(error)))
    assert results[0] == results[1]


@pytest.mark.parametrize("kind", ["SparseMatrix", "ImmutableSparseMatrix"])
def test_sparse_callback_coordinate_types_match_source(kind):
    outputs = []
    for lib in [sp, sr]:
        matrix = getattr(lib, kind)(2, 2, lambda i, j: i + j)
        outputs.append(
            [
                (type(i).__name__, type(j).__name__, str(value))
                for (i, j), value in matrix.iter_items()
            ]
        )
    assert outputs[0] == outputs[1]


@pytest.mark.parametrize("lib", [sp, sr])
def test_base_iterator_accepts_arbitrary_size_range_bounds(lib):
    module = importlib.import_module(lib.__name__ + ".matrices.matrixbase")

    class Receiver:
        rows = 2**80
        cols = 1

        def __getitem__(self, key):
            return 1

    iterator = module.MatrixBase._eval_iter_items(Receiver())
    assert next(iterator) == ((0, 0), 1)
    assert next(iterator) == ((1, 0), 1)
    iterator.close()
