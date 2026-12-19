"""An ordinary series must retain the leading term after exp-scale cancellation."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("op", ["series", "nseries"])
@pytest.mark.parametrize("side, exponent", [("+", -2), ("-", 2)])
@pytest.mark.parametrize("power", [1, 2])
def test_flat_exponential_quotient_has_unit_constant(op, side, exponent, power):
    x = s.Symbol("x")
    u = (exponent if power == 1 else -2) / x**power
    t = s.exp(u)
    expr = (s.exp(t) - 1) / t
    series = getattr(expr, op)(x, 0, 4, dir=side)
    assert series == 1 + s.O(x**4, (x, 0))
