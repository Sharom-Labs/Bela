"""The public helper deliberately differs from the solver's corrected kernel."""

from sympy_bela.sympy import Dummy, symbols
from sympy_bela.sympy.solvers.ode.riccati import get_gen_sol_from_part_sol


def test_existing_dummy_is_not_replaced_with_a_fresh_constant():
    x = symbols("x")
    constant = Dummy("constant")
    result = get_gen_sol_from_part_sol([constant, constant], None, x)
    assert result == constant


def test_one_solution_keeps_public_coefficient_and_has_no_new_constant():
    x = symbols("x")
    result = get_gen_sol_from_part_sol([0], 2, x)
    assert result == 1 / (2 * x)
    assert result.free_symbols == {x}
