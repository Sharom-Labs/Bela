"""A unit denominator must not bypass exact coefficient-unit normalization."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("full", [False, True])
@pytest.mark.parametrize(
    "source",
    [
        "-x*(y + 1)",  # Project shrinker: 47 paired frozen/current attempts.
        "-x*(y + 5)",
        "-7*x*(r + 2)",
        "1 - x*(y + 1)",
        "x*(1 - exp(12)) + y",
        "x*(y + 5)",
        "x**2 - x*(y + 1) + 2",
    ],
)
def test_exact_polynomial_apart_coefficient_units(source, full):
    def observe(lib):
        x, y, r = lib.Symbol("x"), lib.Symbol("y"), lib.Symbol("r", real=True)
        expr = eval(source, {**vars(lib), "x": x, "y": y, "r": r})
        result = lib.apart(expr, x, full=full)
        # Supplemental exact specialization does not replace the symbolic call.
        for point in (-2, 0, 1, 3):
            difference = (result - expr).subs(x, point).subs(y, 2).subs(r, 3)
            assert lib.expand(difference) == 0
        return lib.srepr(result)

    assert observe(sympy_bela) == observe(sympy)


def test_inexact_unit_polynomial_keeps_its_coefficient():
    # Inexact unit-denominator arithmetic retains the old shortcut; it is not
    # an invitation to materialize a tiny Float's exact rational denominator.
    for lib in (sympy, sympy_bela):
        x = lib.Symbol("x")
        coefficient = lib.Float("1e-10000", 30)
        result = lib.apart(coefficient * x, x)
        assert result.subs(x, 1) == coefficient
