"""``adjoint`` and ``conjugate`` of N-dimensional arrays against SymPy."""

import importlib
import inspect

import pytest
from compat_imports import import_compat


def owner(root):
    return importlib.import_module(root + ".tensor.array.ndim_array")


@pytest.mark.parametrize(
    "name", ["adjoint", "_eval_adjoint", "conjugate", "_eval_conjugate"]
)
def test_signatures(name):
    actual = getattr(owner("sympy_bela").NDimArray, name)
    reference = getattr(owner("sympy").NDimArray, name)
    assert inspect.signature(actual) == inspect.signature(reference)


@pytest.mark.parametrize(
    "kind",
    [
        "ImmutableDenseNDimArray",
        "ImmutableSparseNDimArray",
        "MutableDenseNDimArray",
        "MutableSparseNDimArray",
    ],
)
@pytest.mark.parametrize("shape", [(2, 2), (1, 4), (4,), (), (1, 2, 2)])
@pytest.mark.parametrize("method", ["adjoint", "conjugate"])
def test_canonical_arrays(kind, shape, method):
    def run(root, kind):
        lib = import_compat(root)
        data = [1 + lib.I, lib.Symbol("z"), 0, 2 - lib.I] if shape else [lib.I]
        array = getattr(lib, kind)(data, shape)
        try:
            result = getattr(array, method)()
        except (ValueError, AttributeError) as error:
            return type(error).__name__, str(error)
        return type(result).__name__, str(result), result.shape

    # Conjugation must not depend on mutability. SymPy's mutable arrays
    # lack the `func` attribute its conjugation implementation uses.
    reference_kind = kind.replace("Mutable", "Immutable")
    expected = run("sympy", reference_kind)
    if expected[0] == reference_kind:
        expected = (kind, *expected[1:])
    assert run("sympy_bela", kind) == expected
