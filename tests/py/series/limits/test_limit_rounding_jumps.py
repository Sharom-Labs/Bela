"""A rounded divisor can vanish throughout one side of a limit point."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize(
    ("rounding", "undefined_side", "regular_side", "value"),
    [(s.floor, "+", "-", 5), (s.ceiling, "-", "+", 7)],
)
def test_limit_preserves_domain_of_rounded_divisor(
    rounding, undefined_side, regular_side, value
):
    x = s.Symbol("x")
    f = rounding(x)
    expr = (f**2 - 9) / (f - 3)
    assert s.limit(expr, x, 3, dir=regular_side) == value
    for side in (undefined_side, "+-"):
        assert s.limit(expr, x, 3, dir=side) == s.Limit(expr, x, 3, dir=side)


@pytest.mark.parametrize(
    "expression,point,left,right",
    [
        (lambda x: 2 ** s.floor(x), 2, 2, 4),
        (lambda x: x ** s.floor(x), 2, 2, 4),
        (lambda x: s.floor(x) ** x, 2, 1, 4),
        (lambda x: 3 ** s.ceiling(1 - s.sin(x)), 0, 9, 3),
        (lambda x: s.frac(x) ** x, 1, 1, 0),
        (lambda x: s.frac(x) ** (1 / x), 0, s.E, 0),
    ],
)
def test_powers_use_the_punctured_rounding_germ(expression, point, left, right):
    x = s.Symbol("x")
    assert s.limit(expression(x), x, point, dir="-") == left
    assert s.limit(expression(x), x, point, dir="+") == right
