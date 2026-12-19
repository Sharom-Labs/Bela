"""Tri-state structure and simplify-flag semantics, checked against SymPy."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr


@pytest.mark.parametrize("ctor", ["Matrix", "ImmutableMatrix"])
@pytest.mark.parametrize(
    "data",
    [
        [[0, "x"], [0, 0]],
        [[0, "x"], [1, 0]],
        [[1, 0], [0, 1]],
        [[0, 0], [0, 0]],
    ],
)
@pytest.mark.parametrize(
    "name",
    [
        "is_zero_matrix",
        "is_diagonal",
        "is_upper",
        "is_lower",
        "is_hermitian",
        "is_Identity",
        "is_echelon",
        "is_upper_hessenberg",
        "is_lower_hessenberg",
        "is_weakly_diagonally_dominant",
        "is_strongly_diagonally_dominant",
    ],
)
def test_structure_preserves_unknown(ctor, data, name):
    results = []
    for module in (sp, sr):
        matrix = getattr(module, ctor)(
            [[module.sympify(v) for v in row] for row in data]
        )
        result = getattr(matrix, name)
        if callable(result):
            result = result()
        results.append((type(result).__name__, result))
    assert results[0] == results[1]


@pytest.mark.parametrize("ctor", ["Matrix", "ImmutableMatrix"])
@pytest.mark.parametrize("name", ["is_symmetric", "is_anti_symmetric"])
@pytest.mark.parametrize("simplify", [True, False, 0, None, ""])
@pytest.mark.parametrize(
    "data",
    [
        [[0, "sin(x)**2+cos(x)**2"], [1, 0]],
        [[0, "sin(x)**2+cos(x)**2"], [-1, 0]],
        [[0, "x**2+2*x+1"], ["(x+1)**2", 0]],
    ],
)
def test_structure_simplification_uses_truth_and_full_simplify(
    ctor, name, simplify, data
):
    results = []
    for module in (sp, sr):
        matrix = getattr(module, ctor)(
            [[module.sympify(v) for v in row] for row in data]
        )
        results.append(getattr(matrix, name)(simplify=simplify))
    assert results[0] == results[1]
