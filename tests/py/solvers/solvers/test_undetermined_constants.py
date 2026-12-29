"""An equation with a power of a constant like `f(2)` ends in an answer.

SymPy rewrites the constant again and again until a RecursionError."""

import pytest
import sympy_bela.sympy as sp

x, y = sp.symbols("x y")
f, g = sp.Function("f"), sp.Function("g")

CONSTANTS = [
    1 / f(2),
    f(2) ** 2,
    1 / (1 + f(2)),
    1 / sp.gamma(sp.zoo),
    sp.sqrt(sp.gamma(sp.zoo)),
    1 / sp.besselj(0, sp.nan),
]


@pytest.mark.parametrize("constant", CONSTANTS)
def test_unsolvable_equation(constant):
    for equation in (
        g(x, constant),
        sp.besselj(x, constant),
        y + sp.legendre(x, constant),
        g(x**2, constant),
    ):
        with pytest.raises(NotImplementedError):
            sp.solve(equation, x)


def test_constant_in_an_exponent():
    c = 1 / f(2)
    with pytest.raises(NotImplementedError):
        sp.solve(g(x**c), x)
    assert sp.solve(x**c - 3, x) == [3 ** f(2)]


def test_constant_in_a_solvable_equation():
    c = 1 / f(2)
    assert sp.solve(sp.tan(x) + c, x) == [-sp.atan(c)]
    assert sp.solve(f(2) ** x - c, x) == [-1]


def test_condition_without_a_symbol():
    """The conditions of the Piecewise for `arg` have no symbol to solve for."""
    with pytest.raises(NotImplementedError):
        sp.solve(g(x, sp.arg(sp.sqrt(f(2)))), x)
    choice = sp.Piecewise((x > 1, f(2) > 0), (x > 2, True))
    assert choice.rewrite(sp.ITE) == sp.ITE(f(2) > 0, x > 1, x > 2)
