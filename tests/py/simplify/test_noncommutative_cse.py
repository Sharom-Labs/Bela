"""`cse` keeps the value of noncommutative expressions."""

import itertools

import pytest
from sympy_bela.sympy import (
    Dummy,
    MatrixSymbol,
    cse,
    exp,
    expand,
    numbered_symbols,
    symbols,
)

A, B, C = symbols("A B C", commutative=False)
x, y = symbols("x y")


def put_back(replacements, expression):
    for symbol, value in reversed(replacements):
        expression = expression.subs(symbol, value)
    return expression


EXPRESSIONS = [
    x * (A + B) + A * B * (A + B),
    A**-1 * B**-1 * A**-1,
    (A + B) ** 2 + A * (A + B) * B,
    exp(A) * B * exp(A),
    A * B * C * A * B + x * y * A * B + x * y,
    (A + B + C) * A * (A + B),
]


@pytest.mark.parametrize("symbols", [None, numbered_symbols("t", cls=Dummy)])
@pytest.mark.parametrize("expression", EXPRESSIONS)
def test_cse_of_a_noncommutative_expression(expression, symbols):
    replacements, (reduced,) = cse(expression, symbols=symbols)
    assert replacements
    assert expand(put_back(replacements, reduced) - expression) == 0
    for symbol, value in replacements:
        assert symbol.is_commutative == put_back(replacements, value).is_commutative


def test_cse_of_several_expressions():
    for pair in itertools.combinations(EXPRESSIONS, 2):
        replacements, reduced = cse(pair)
        assert [expand(put_back(replacements, e)) for e in reduced] == [
            expand(e) for e in pair
        ]
    M, N = MatrixSymbol("M", 2, 2), MatrixSymbol("N", 2, 2)
    ((symbol, value),), _ = cse([(M + N) * M, (M + N) * N])
    assert (symbol.shape, value) == ((2, 2), M + N)
