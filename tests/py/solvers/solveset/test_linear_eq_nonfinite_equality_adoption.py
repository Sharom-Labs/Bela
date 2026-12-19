"""The adopted cancellation-safe Eq changes one old error-to-result guard."""

import pytest
import sympy_bela.sympy as s


def test_original_input_old_error_and_new_exact_coefficients():
    x = s.Symbol("x")
    equation = s.Eq(x, x + 1)
    # x=oo disproves the old unconditional False; finite-field linear
    # conversion still correctly extracts the coefficients of 0 = 1.
    assert equation is not s.S.false
    assert equation.subs(x, s.oo) is s.S.true
    assert s.linear_eq_to_matrix(equation, x) == (s.Matrix([[0]]), s.Matrix([[1]]))


@pytest.mark.parametrize(
    "assumptions", [{"finite": True}, {"real": True}, {"complex": True}]
)
def test_finite_symbol_boolean_error_is_unchanged(assumptions):
    x = s.Symbol("x", **assumptions)
    assert s.Eq(x, x + 1) is s.S.false
    with pytest.raises(ValueError):
        s.linear_eq_to_matrix(s.Eq(x, x + 1), x)
    assert s.linear_eq_to_matrix(s.Eq(x, x + 1, evaluate=False), x) == (
        s.Matrix([[0]]),
        s.Matrix([[1]]),
    )
