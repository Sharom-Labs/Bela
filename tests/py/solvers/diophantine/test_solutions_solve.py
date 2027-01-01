"""Each tuple of `diophantine` solves the equation, in the order of `syms`."""

from itertools import permutations, product

import pytest
from sympy_bela.sympy import diophantine, symbols

x, y, z = symbols("x y z", integer=True)


@pytest.mark.parametrize("syms", list(permutations((x, y, z))))
def test_order_of_syms(syms):
    equation = z - 2 * x - 3 * y
    solutions = diophantine(equation, syms=syms)
    assert solutions
    for solution in solutions:
        assert equation.subs(dict(zip(syms, solution)), simultaneous=True).expand() == 0


@pytest.mark.parametrize(
    "equation",
    [x**2 + x + y**2 - 2, x**2 + y**2 - x * y - 7, x**2 + 2 * y**2 - 9],
)
def test_permuted_signs_are_solutions(equation):
    # All solutions have |x|, |y| <= 5, as the forms are positive definite.
    expected = {
        point
        for point in product(range(-5, 6), repeat=2)
        if equation.subs(dict(zip((x, y), point))) == 0
    }
    assert set(diophantine(equation, permute=True)) == expected
