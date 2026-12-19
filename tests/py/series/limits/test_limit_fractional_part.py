"""A symbolic fractional part must not lose its integer offset or jump."""

import pytest
import sympy_bela.sympy as s


def test_modulo_at_infinity_does_not_discard_a_symbolic_modulus():
    x, a = s.symbols("x a")
    expr = s.Mod(x, a)
    held = s.limit(expr, x, s.oo)
    assert held == s.Limit(expr, x, s.oo, dir="-")
    assert held.subs(a, 2).doit() == s.AccumBounds(0, 2)


@pytest.mark.parametrize("assumption", ["real", "positive"])
@pytest.mark.parametrize("power", [2, 3])
def test_symbolic_fractional_part_limit_retains_unknown_jump(assumption, power):
    x = s.Symbol("x")
    r = s.Symbol("r", **{assumption: True})
    expr = s.frac(s.E * x**power / r)
    result = s.limit(expr, x, 1, dir="+-")
    assert result == s.Limit(expr, x, 1, dir="+-")
    assert result.subs(r, 2).doit() == s.E / 2 - 1
    with pytest.raises(ValueError, match="limit does not exist"):
        result.subs(r, s.E).doit()


@pytest.mark.parametrize("direction", ["+", "-", "+-"])
@pytest.mark.parametrize("scale, offset", [(2, 0), (1, 3)])
def test_fractional_part_jump_inside_arithmetic(direction, scale, offset):
    x = s.Symbol("x")
    r = s.Symbol("r", real=True)
    f = scale * s.frac(s.E * x**2 / r) + offset
    result = s.limit(f, x, 1, dir=direction)
    assert result == s.Limit(f, x, 1, dir=direction)
    assert result.subs(r, 2).doit() == scale * (s.E / 2 - 1) + offset
    if direction == "+-":
        with pytest.raises(ValueError, match="limit does not exist"):
            result.subs(r, s.E).doit()
    else:
        assert result.subs(r, s.E).doit() == offset + (0 if direction == "+" else scale)
