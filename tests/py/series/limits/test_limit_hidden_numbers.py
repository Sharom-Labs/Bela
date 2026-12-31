"""Limits that need the sign of a number that is 0 or has none."""

import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
a = s.Symbol("a", positive=True)


@pytest.mark.parametrize("base", [2, 3, 5])
def test_an_exponent_that_is_zero_without_being_written_so(base):
    # The exponents of `f` and of its other form differ by
    # `1 - log((b*sqrt(b))**(2/(3*log(b))))`, which is 0.
    f = s.sqrt(base) ** (3 * x)
    assert s.limit(f / (1 + f), x, s.oo) == 1
    g = s.sqrt(base) ** (-3 / x)
    assert s.limit(g / (1 + g), x, 0, "-") == 1
    assert s.limit(g / (1 + g), x, 0, "+") == 0
