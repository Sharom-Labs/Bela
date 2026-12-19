"""#29915: exact fraction splitting must not evaluate a held power."""

import pytest
import sympy_bela.sympy as s


def test_original_fraction_29915():
    u = s.Pow(2, -2, evaluate=False)
    assert s.fraction(u, exact=True) == (1, s.Pow(2, 2, evaluate=False))


@pytest.mark.parametrize("base", [s.Integer(2), s.Integer(4), s.Integer(-4), s.E])
@pytest.mark.parametrize("exponent", [-2, -s.S.Half, -3 * s.S.Half])
def test_held_denominators_preserve_all_arguments_and_numeric_value(base, exponent):
    expression = s.Pow(base, exponent, evaluate=False)
    numerator, denominator = s.fraction(expression, exact=True)
    expected = s.Pow(base, -exponent, evaluate=False)
    assert numerator == 1
    assert denominator == expected
    assert denominator.func is s.Pow
    assert denominator.args == (base, -exponent)
    assert s.simplify(numerator / denominator - expression) == 0
    assert s.fraction(expression) == (1, s.Pow(base, -exponent))


def test_symbolic_exponents_and_noncommuting_powers_keep_existing_contract():
    x = s.Symbol("x")
    operator = s.Symbol("A", commutative=False)
    assert s.fraction(s.exp(-x), exact=True) == (s.exp(-x), 1)
    assert s.fraction(operator**-2, exact=True) == (operator**-2, 1)
    assert s.fraction(s.Pow(x, -1, evaluate=False), exact=True) == (1, x)
    assert s.fraction(s.Pow(x, 2, evaluate=False), exact=True) == (
        s.Pow(x, 2, evaluate=False),
        1,
    )
