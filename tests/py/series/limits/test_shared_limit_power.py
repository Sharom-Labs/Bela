"""Public power-limit method signature and strict Pow input."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_signature():
    assert inspect.signature(sympy_bela.Limit.pow_heuristics) == inspect.signature(
        sympy.Limit.pow_heuristics
    )


@pytest.mark.parametrize("s", [sympy_bela, sympy])
def test_finite_power_limit(s):
    x = s.Symbol("x")
    receiver = s.Limit(1, x, s.oo)
    assert receiver.pow_heuristics((1 + 1 / x) ** x) == s.E
    assert receiver.pow_heuristics(x**2) is None
    with pytest.raises(AttributeError, match="base"):
        receiver.pow_heuristics(x)


@pytest.mark.parametrize(
    "slope, offset, at", [(1, 0, sympy_bela.oo), (2, -3, sympy_bela.oo), (-2, -3, -sympy_bela.oo)]
)
def test_zero_base_power_with_eventually_positive_exponent(slope, offset, at):
    x = sympy_bela.Symbol("x")
    power = sympy_bela.S.Zero ** (slope * x + offset)
    assert sympy_bela.limit(power, x, at) == 0
    assert sympy_bela.Limit(power, x, at).doit() == 0


@pytest.mark.parametrize("rate", [1, 3])
def test_negative_ray_power_with_diverging_phase(rate):
    x = sympy_bela.Symbol("x")
    power = x ** (rate / x)
    assert sympy_bela.limit(power, x, 0, dir="-") == sympy_bela.zoo
    assert sympy_bela.limit(power, x, 0, dir="+") == 0


def test_zero_base_power_does_not_assume_a_symbolic_slope_is_positive():
    x, a = sympy_bela.symbols("x a", real=True)
    power = sympy_bela.S.Zero ** (a * x)
    assert sympy_bela.limit(power.subs(a, 0), x, sympy_bela.oo) == 1
    assert sympy_bela.limit(power, x, sympy_bela.oo) != 0
    assert sympy_bela.limit(power.subs(a, -1), x, sympy_bela.oo) != 0
