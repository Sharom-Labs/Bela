"""An equation in several unknowns beside bounds on each of them."""

import pytest
import sympy_bela.sympy as s

a, b, c = s.symbols("a b c")


@pytest.mark.parametrize("target", [a, b, c])
def test_bounds_and_an_equation_in_three_unknowns(target):
    bounds = [s.Le(0, a), a < 50, s.Le(50, b), b < 150, s.Le(150, c), c < 300]
    total = 100 * a + 1400 * b + 100 * c - 100000
    solution = s.solve([*bounds, total], target)
    equation = s.Eq(target, s.solve(total, target)[0])
    assert solution == s.And(*bounds, equation)
    assert solution.subs({a: 0, b: 60, c: 160}) == s.true
    assert solution.subs({a: 1, b: 60, c: 160}) == s.false


@pytest.mark.parametrize("sign", [1, -1])
def test_infinity_equals_a_sum_of_extended_reals_only_perhaps(sign):
    p, q = s.symbols("p q", extended_real=True)
    r, t = s.symbols("r t", real=True)
    held = s.Eq(sign * s.oo, p + q)
    assert isinstance(held, s.Eq)
    assert held.subs(p, sign * s.oo).subs(q, 0) == s.true
    assert s.Eq(sign * s.oo, r + t) == s.false


def test_unsupported_symbolic_power_equation_among_bounds():
    x, y = s.symbols("x y")
    with pytest.raises(NotImplementedError, match="cannot be solved"):
        s.solve([(x**2) ** y + x - 5, x > 0], x)
