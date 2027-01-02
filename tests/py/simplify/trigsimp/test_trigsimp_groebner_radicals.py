"""Groebner trigsimp of an expression with a radical beside the functions."""

import pytest
import sympy_bela.sympy as s

x, y = s.symbols("x y")


@pytest.mark.parametrize(
    "expression",
    [
        s.sin(x) / s.sqrt(y),
        s.I / s.sqrt(y),
        -s.I / y ** s.Rational(3, 2),
        (1 + s.cos(x)) / (s.sqrt(y) * s.sin(x)),
        (s.sin(x) ** 2 + s.cos(x) ** 2) / s.sqrt(y),
    ],
)
def test_the_value_is_kept(expression):
    simplified = s.trigsimp(expression, method="groebner")
    for point in ({x: 0.7, y: 1.9}, {x: -1.3, y: -0.6}, {x: 2.1, y: 0.4 + 0.3j}):
        assert abs(s.N((simplified - expression).subs(point))) < 1e-12
