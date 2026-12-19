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
