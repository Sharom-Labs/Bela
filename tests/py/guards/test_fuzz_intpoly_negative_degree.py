"""Continuous fuzz seed 147 case 270: polygon integration with a hugely
negative maximum degree (#109)."""

import pytest


@pytest.mark.parametrize("bp", [-2, -3, -4, -100, 2, 3])
def test_gradient_terms_match_the_reference(bp, stored_sympy_reference):
    from sympy_bela.sympy.integrals.intpoly import gradient_terms

    def reference():
        from sympy.integrals.intpoly import gradient_terms

        return str(gradient_terms(bp))

    expected = stored_sympy_reference("str(gradient_terms(bp))", {"bp": bp}, reference)
    assert str(gradient_terms(bp)) == expected


def test_huge_negative_gradient_table_is_a_memory_error():
    from sympy_bela.sympy.integrals.intpoly import gradient_terms

    for bp in (-2147483648, -(2**40)):
        with pytest.raises(MemoryError):
            gradient_terms(bp)


@pytest.mark.parametrize("bp", [2**31, 2**62, 10**6])
def test_huge_three_variable_gradient_table_is_a_memory_error(bp):
    # Building it would take hours (the loop is cubic in the degree).
    from sympy_bela.sympy.integrals.intpoly import gradient_terms

    with pytest.raises(MemoryError):
        gradient_terms(bp, 3)


@pytest.mark.parametrize("bp", [-1, -5, -(2**63)])
def test_negative_three_variable_gradient_table_is_empty(bp):
    from sympy_bela.sympy.integrals.intpoly import gradient_terms

    assert gradient_terms(bp, 3) == []
