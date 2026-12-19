"""Block bounds retain Python numeric types, not just their printed forms."""

import importlib

import pytest


@pytest.mark.parametrize("sizes", [[1, 2, 3], [1.5, 2, 3.5], [True, 2, False]])
def test_bounds_preserves_builtin_types(sizes):
    observed = []
    for library in ("sympy", "sympy_bela"):
        bounds = importlib.import_module(
            library + ".matrices.expressions.blockmatrix"
        ).bounds
        result = bounds(sizes)
        observed.append([[(type(x).__name__, str(x)) for x in pair] for pair in result])
    assert observed[0] == observed[1]


@pytest.mark.parametrize("bad", ["x", None, [2]])
def test_bounds_does_not_sympify_non_numeric_sizes(bad):
    errors = []
    for library in ("sympy", "sympy_bela"):
        bounds = importlib.import_module(
            library + ".matrices.expressions.blockmatrix"
        ).bounds
        with pytest.raises(TypeError) as caught:
            bounds([1, bad])
        errors.append(str(caught.value))
    assert errors[0] == errors[1]
