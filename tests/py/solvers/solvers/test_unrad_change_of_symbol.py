"""Where radicals are removed with another symbol, the old one is gone."""

import pytest
from sympy_bela.sympy import Rational, S, cbrt, solve, solveset, sqrt, symbols
from sympy_bela.sympy.solvers.solvers import unrad

z = symbols("z")

EQUATIONS = [
    (-(z ** Rational(3, 2)) + cbrt(3 * z - 1) / 2 + Rational(1, 2), 1.104899312904497),
    (z ** Rational(3, 2) - cbrt(z + 1) - 1, 1.79702),
    (-(z ** Rational(3, 2)) - (z - 1) ** Rational(2, 3) + 2, 1.325781),
    (z * sqrt(z) - cbrt(z + 1) + z - 1, 1.111325),
]


@pytest.mark.parametrize("equation, root", EQUATIONS)
def test_one_symbol_is_left(equation, root):
    result, (new, relation) = unrad(equation, z)
    assert result.free_symbols == {new}
    assert relation.free_symbols == {new, z}


@pytest.mark.parametrize("equation, root", EQUATIONS)
def test_the_roots_are_found(equation, root):
    found = solve(equation, z)
    assert len(found) == 1
    assert abs(found[0].n() - root) < 1e-5


def test_no_condition_on_itself():
    equation = EQUATIONS[2][0]
    found = solveset(equation, z, S.Reals)
    assert not found.free_symbols
