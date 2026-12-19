"""`solve` gives the generic inverse of a principal root or inverse function.

The answer holds where the target is a value of the function. `solveset`
states that condition. `solve` gives no answer only where the assumptions or
the numbers settle that the target is no such value.
"""

import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
a = s.Symbol("a")
INVERSES = [
    (s.asin, s.sin),
    (s.acos, s.cos),
    (s.atan, s.tan),
    (s.acot, s.cot),
    (s.asec, s.sec),
    (s.acsc, s.csc),
    (s.acosh, s.cosh),
    (s.asech, s.sech),
    (s.acoth, s.coth),
    (s.acsch, s.csch),
    (s.asinh, s.sinh),
    (s.log, s.exp),
    (s.sqrt, lambda t: t**2),
]


@pytest.mark.parametrize(("func", "inverse"), INVERSES)
def test_generic_target_has_the_generic_inverse(func, inverse):
    assert s.solve(func(x) - a, x) == [inverse(a)]


def test_formulas_are_rearranged():
    b, g, t = s.symbols("b g T")
    k = s.Symbol("k", integer=True)
    p = s.Symbol("p", positive=True)
    assert s.solve(a * s.sqrt(x) - 1, x) == [a**-2]
    assert s.solve(t - 2 * s.pi * s.sqrt(x / g), x) == [g * t**2 / (4 * s.pi**2)]
    assert s.solve(a - b * s.asin(x), x) == [s.sin(a / b)]
    assert s.solve(k - s.sqrt(x), x) == [k**2]
    assert s.solve(k - x**p, x) == [k ** (1 / p)]


@pytest.mark.parametrize(
    ("func", "target"),
    [
        (s.asin, 2),
        (s.acos, -1),
        (s.atan, s.pi / 2),
        (s.acosh, -1),
        (s.sqrt, -1),
        (s.sqrt, s.Symbol("n", negative=True)),
        (s.acos, s.Symbol("n", negative=True)),
        (s.acosh, s.Symbol("n", negative=True)),
        (s.acos, -1 - s.Symbol("p", positive=True)),
    ],
)
def test_a_target_settled_outside_the_range_has_no_solution(func, target):
    assert s.solve(func(x) - target, x) == []
    assert s.solve(3 * func(x + 1) - 3 * target, x) == []


def test_a_complex_target_is_not_held_to_the_real_range():
    assert s.solve(s.asin(x) - 1 - s.I, x) == [s.sin(1 + s.I)]
    assert s.solve(s.sqrt(x) - 1 + s.I, x) == [(1 - s.I) ** 2]


def test_proved_principal_inversions_and_polynomials_stay_available():
    nonnegative = s.Symbol("a", nonnegative=True)
    p = s.Symbol("p", positive=True)
    assert s.solve(nonnegative - s.sqrt(x), x) == [nonnegative**2]
    assert s.solve(nonnegative - x**p, x) == [nonnegative ** (1 / p)]
    assert s.solve(x**2 - 16, x) == [-4, 4]
