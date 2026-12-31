"""pdsolve for nonlinear equations of the first order: complete integrals."""

import pytest
import sympy_bela.sympy as s
from pde_checking import U, check, x, y

p, q = U.diff(x), U.diff(y)


@pytest.mark.parametrize(
    "equation",
    [
        p * q - 1,
        p**2 + q**2 - 9,
        x * p + y * q + p * q - U,
        p * q - U,
        p**2 + q**2 - U,
        p**2 - q**2 - x + y,
        p * q - x * y,
        p * x + q * y - p * q,
        p**2 * y * (1 + x**2) - q * x**2,
        2 * U * x - p * x**2 - 2 * q * x * y + p * q,
    ],
)
def test_complete_integral(equation):
    C1, C2 = s.symbols("C1 C2")
    for solution in check(equation):
        assert {C1, C2} <= solution.free_symbols


def test_both_signs_of_a_root():
    solutions = check(U**2 * (p**2 + q**2 + 1) - 1)
    first, second = (solution.rhs for solution in solutions)
    assert s.simplify(first + second) == 0


def test_an_answer_for_a_part_of_the_constants_is_not_returned():
    """The first answer to come up has the slopes (C1 - 1)**2/C1**2 and 1/C1**2."""
    check(s.sqrt(p) + s.sqrt(q) - 1)
    with pytest.raises(NotImplementedError):
        s.pdsolve(s.sqrt(p) + s.sqrt(q) - 2 * x)
