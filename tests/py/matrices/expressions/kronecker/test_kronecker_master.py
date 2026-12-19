"""Master #30273: combine Kronecker sums only by valid linearity."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.matrices.expressions import combine_kronecker


@pytest.mark.parametrize("slots", [2, 3])
def test_independent_slots_do_not_merge(slots):
    left = [S.MatrixSymbol(f"A{i}", 2, 2) for i in range(slots)]
    right = [S.MatrixSymbol(f"B{i}", 2, 2) for i in range(slots)]
    expression = S.KroneckerProduct(*left) + S.KroneckerProduct(*right)
    assert combine_kronecker(expression) == expression


@pytest.mark.parametrize("slot", [0, 1, 2])
def test_one_differing_slot_merges_with_coefficients(slot):
    factors = [S.MatrixSymbol(f"A{i}", 2, 2) for i in range(3)]
    other = S.MatrixSymbol("B", 2, 2)
    right = list(factors)
    right[slot] = other
    expected = list(factors)
    expected[slot] = 2 * factors[slot] + 3 * other
    expression = 2 * S.KroneckerProduct(*factors) + 3 * S.KroneckerProduct(*right)
    assert combine_kronecker(expression) == S.KroneckerProduct(*expected)


def test_greedy_merge_keeps_unmergeable_partners():
    A, B, X, Y = [S.MatrixSymbol(n, 2, 2) for n in "ABXY"]
    expression = (
        S.KroneckerProduct(A, X) + S.KroneckerProduct(B, X) + S.KroneckerProduct(A, Y)
    )
    # The pinned source's canonical MatAdd order chooses the first partner.
    expected = S.KroneckerProduct(A, X + Y) + S.KroneckerProduct(B, X)
    assert combine_kronecker(expression) == expected


def test_numeric_value_is_preserved():
    A, B, X, Y = [S.MatrixSymbol(n, 2, 2) for n in "ABXY"]
    replacements = {
        A: S.Matrix([[1, 2], [3, 4]]),
        B: S.Matrix([[0, 1], [1, 0]]),
        X: S.Matrix([[2, 0], [0, 2]]),
        Y: S.Matrix([[1, 1], [0, 1]]),
    }
    for expression in [
        S.KroneckerProduct(A, X) + S.KroneckerProduct(B, Y),
        2 * S.KroneckerProduct(A, X) + 3 * S.KroneckerProduct(B, X),
        S.KroneckerProduct(A, X) + S.KroneckerProduct(B, X) + S.KroneckerProduct(A, Y),
    ]:
        assert combine_kronecker(expression).subs(
            replacements
        ).doit().as_explicit() == (expression.subs(replacements).doit().as_explicit())
