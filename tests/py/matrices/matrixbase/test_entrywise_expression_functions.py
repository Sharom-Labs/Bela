"""Expression functions operate on the entries of an explicit Matrix."""

from functools import partial

import sympy_bela.sympy as sympy_bela
import pytest
from hypothesis import given
from hypothesis import strategies as st


def test_factor_matrix_entry_exposes_normalization_constant():
    k, x, ell = sympy_bela.symbols("k x l")
    rad = sympy_bela.sqrt(133)
    a = (-35 + 3 * rad) / (7 * (-23 + 2 * rad))
    entry = -k * ell**2 * x * a * (ell - x) + k * x**2 * (ell - x) ** 2

    result = sympy_bela.factor(sympy_bela.Matrix([entry]))[0, 0]
    assert result == sympy_bela.factor(entry)
    assert k not in (result**2).subs(k**2, 3).free_symbols


def test_factor_matrix_uses_the_requested_coefficient_field():
    x = sympy_bela.Symbol("x")
    root = sympy_bela.sqrt(2)
    matrix = sympy_bela.ImmutableMatrix([[x**2 - 2, 0]])

    assert sympy_bela.factor(matrix, x, extension=root) == sympy_bela.ImmutableMatrix(
        [[(x - root) * (x + root), 0]]
    )


@st.composite
def polynomial_matrices(draw):
    rows = draw(st.integers(1, 3))
    cols = draw(st.integers(1, 3))
    term = st.tuples(st.integers(-3, 3), st.integers(1, 3), st.booleans())
    coefficients = draw(
        st.lists(term, min_size=2 * rows * cols, max_size=2 * rows * cols)
    )
    return rows, cols, coefficients


@pytest.mark.parametrize("kind", ["Matrix", "ImmutableSparseMatrix"])
@given(data=polynomial_matrices())
def test_factor_matrix_matches_scalar_factorization(kind, data):
    rows, cols, coefficients = data
    x = sympy_bela.Symbol("x")
    root = sympy_bela.sqrt(2)
    values = [
        sympy_bela.Rational(p, q) * (root if irrational else 1)
        for p, q, irrational in coefficients
    ]
    entries = [
        sympy_bela.expand((x + a) * (x + b)) for a, b in zip(values[::2], values[1::2])
    ]
    matrix = getattr(sympy_bela, kind)(rows, cols, entries)

    result = sympy_bela.factor(matrix)
    assert result.shape == matrix.shape
    assert list(result) == [sympy_bela.factor(entry) for entry in entries]


@pytest.mark.parametrize(
    "kind", ["Matrix", "ImmutableDenseMatrix", "ImmutableSparseMatrix"]
)
@pytest.mark.parametrize(
    "operation", ["expand", "simplify", "cancel", "together", "apart"]
)
def test_matrix_expression_functions_match_scalar_calls(kind, operation):
    x = sympy_bela.Symbol("x")
    f, e = {
        "expand": (sympy_bela.expand, (x + 1) ** 3),
        "simplify": (sympy_bela.simplify, sympy_bela.sin(x) ** 2 + sympy_bela.cos(x) ** 2),
        "cancel": (sympy_bela.cancel, (x**2 - 1) / (x - 1)),
        "together": (sympy_bela.together, 1 / (x + 1) + 1 / (x - 1)),
        "apart": (partial(sympy_bela.apart, x=x), 1 / (x**2 - 1)),
    }[operation]
    matrix = getattr(sympy_bela, kind)([[e, 0], [e + 1, x]])

    result = f(matrix)
    assert result.shape == matrix.shape
    assert list(result) == [f(entry) for entry in matrix]
