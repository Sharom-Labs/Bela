"""The SymPy-private array-expression editor (``_EditArrayContraction``,
``_ArgE``) and ``get_rank``, compared with SymPy."""

import importlib

import pytest
import sympy.tensor.array.expressions.array_expressions as reference
import sympy_bela.sympy.tensor.array.expressions.array_expressions as ours
from compat_imports import import_compat


@pytest.fixture(params=["sympy", "sympy_bela"])
def env(request):
    lib = import_compat(request.param)
    mod = importlib.import_module(
        request.param + ".tensor.array.expressions.array_expressions"
    )
    return lib, mod


def make(env, kind="contraction"):
    lib, mod = env
    a = lib.MatrixSymbol("A", 2, 2)
    tp = mod.ArrayTensorProduct(a, a)
    if kind == "product":
        base = tp
    elif kind == "diagonal":
        base = mod.ArrayDiagonal(tp, (0, 3))
    elif kind == "nested":
        tp = mod.ArrayTensorProduct(a, a, a)
        base = mod.ArrayDiagonal(mod.ArrayContraction(tp, (1, 2)), (0, 3))
    else:
        base = mod.ArrayContraction(tp, (1, 2))
    return mod._EditArrayContraction(base)


@pytest.mark.parametrize("kind", ["product", "contraction", "diagonal", "nested"])
def test_index_counts_and_expression_roundtrip(env, kind):
    editor = make(env, kind)
    assert editor.number_of_contraction_indices == (
        0 if kind in ("product", "diagonal") else 1
    )
    assert editor.number_of_diagonal_indices == (
        1 if kind in ("diagonal", "nested") else 0
    )
    assert editor.to_array_contraction() is not None


def test_insert_and_index_queries(env):
    _, mod = env
    editor = make(env)
    first, second = editor.args_with_ind
    assert first.element == second.element
    extra = mod._ArgE(first.element, [None, None])
    assert editor.insert_after(first, extra) is None
    assert editor.args_with_ind == [first, extra, second]
    extra.indices[:] = [4, 4]
    assert editor.count_args_with_index(4) == 1
    assert editor.get_args_with_index(4) == [extra]
    assert editor.get_absolute_range(extra) == (2, 4)
    assert editor.get_absolute_free_range(extra) == (1, 1)


@pytest.mark.parametrize(
    "kind", ["scalar", "matrix", "indexed", "indexed_base", "array"]
)
def test_default_rank_and_allocation(kind):
    def run(module):
        package = import_compat(module.__name__.split(".")[0])
        values = {
            "scalar": package.Symbol("x"),
            "matrix": package.MatrixSymbol("M", 2, 3),
            "indexed": package.IndexedBase("A", shape=(2, 3))[0, 0],
            "indexed_base": package.IndexedBase("A"),
            "array": package.Array([[1, 2], [3, 4]]),
        }
        value = values[kind]
        return module.get_rank(value), module._ArgE(value).indices

    assert run(ours) == run(reference)
