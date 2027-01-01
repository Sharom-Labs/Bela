"""The derivative of a Piecewise that has a value of its own at one point."""

import pytest
import sympy_bela.sympy as s

x, a = s.symbols("x a")
P, Eq, Ne = s.Piecewise, s.Eq, s.Ne


@pytest.mark.parametrize(
    "f, point, slope",
    [
        # the function is x everywhere
        (P((0, Eq(x, 0)), (x, True)), 0, 1),
        (P((x, Ne(x, 0)), (0, True)), 0, 1),
        # x**2 everywhere
        (P((9, Eq(x, 3)), (x**2, True)), 3, 6),
        (P((a * x, Eq(x, a)), (x**2, True)), a, 2 * a),
        (P((0, Eq(x, 0)), (s.sin(x), True)), 0, 1),
    ],
)
def test_slope_of_the_function_around(f, point, slope):
    assert s.diff(f, x).subs(x, point) == slope


def test_removable_singularity_keeps_its_form():
    f = P((s.sin(x) / x, Ne(x, 0)), (1, True))
    away = s.cos(x) / x - s.sin(x) / x**2
    assert s.diff(f, x) == P((away, Ne(x, 0)), (0, True))
