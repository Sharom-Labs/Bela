"""Fuzz 2026-11-14: retain formal-entry default inversion compatibility."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("power", [False, True])
@pytest.mark.parametrize(
    "entries",
    [
        "[[-1, -oo], [0, 1]]",
        "[[1, 2], [-oo, -1]]",
        "[[1, 0], [nan, 2]]",
        "[[nan, 0], [2, 1]]",
        "[[0, zoo], [1, 1]]",
        "[[1, 1], [0, oo]]",
        "[[x, 0], [1, oo]]",
        "[[0, 0, 1], [1, 0, 0], [0, 1, zoo]]",
        "[[x, 2, 0], [0, 2, 1], [zoo, 0, 0]]",
        "[[1, x, 2], [2, 0, 0], [0, zoo, -1]]",
        "[[1, 2], [3, 4]]",
        "[[x, 1], [0, 2]]",
    ],
)
def test_default_nonfinite_inverse_matches_live_reference(entries, power):
    def run(module):
        x = module.Symbol("x")
        matrix = module.Matrix(eval(entries, {**vars(module), "x": x}))
        result = matrix**-1 if power else matrix.inv()
        return module.srepr(result)

    assert run(sympy_bela) == run(sympy)
