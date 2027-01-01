"""`solve(..., particular=True)` chooses values for the unknowns only."""

import pytest
import sympy_bela.sympy as s

c, d, y = s.symbols("c d y")


@pytest.mark.parametrize("quick", [True, False])
@pytest.mark.parametrize("factor", [y, 1 / y, s.sqrt(y), 1 / s.sqrt(y)])
def test_parameters_are_not_chosen(factor, quick):
    solution = s.solve([c - d * factor], [c, d], particular=True, quick=quick)
    assert set(solution) == {c, d}
    assert solution[d] != 0
    assert s.simplify(solution[c] - solution[d] * factor) == 0
