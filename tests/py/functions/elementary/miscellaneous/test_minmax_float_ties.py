"""Min/Max filter through numeric frozenset order before selecting ties."""

import itertools

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("function", ["Min", "Max"])
@pytest.mark.parametrize("value", ["-2.5", "2.5", "-1.0", "1.0", "0.5", "0.0"])
@pytest.mark.parametrize(
    "precisions",
    list(itertools.permutations([5, 15, 30], 2))
    + list(itertools.permutations([5, 15, 30])),
)
def test_minmax_float_ties(function, value, precisions):
    def run(module):
        args = [module.Float(value, p) for p in precisions]
        return module.srepr(getattr(module, function)(*args))

    assert run(sympy_bela) == run(sympy), (function, value, precisions)


@pytest.mark.parametrize("function", ["Min", "Max"])
@pytest.mark.parametrize("values", [(1, 1.0), (-1, -1.0), (0, 0.0)])
@pytest.mark.parametrize("reverse", [False, True])
def test_minmax_integer_float_ties(function, values, reverse):
    def run(module):
        args = [module.Integer(values[0]), module.Float(values[1], 30)]
        if reverse:
            args.reverse()
        return module.srepr(getattr(module, function)(*args))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("denominator", [5, 10])
@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("symbolic", [False, True])
def test_nearby_float_and_rational_are_ordered_exactly(denominator, reverse, symbolic):
    from fractions import Fraction

    f = 1.0 / denominator
    assert Fraction(f) > Fraction(1, denominator)
    binary, exact = sympy_bela.Float(f), sympy_bela.Rational(1, denominator)
    args = [binary, exact] if reverse else [exact, binary]
    if symbolic:
        x = sympy_bela.Symbol("x", real=True)
        assert sympy_bela.Min(*args, x) == sympy_bela.Min(exact, x)
        assert sympy_bela.Max(*args, x) == sympy_bela.Max(binary, x)
    else:
        assert sympy_bela.Min(*args) == exact
        assert sympy_bela.Max(*args) == binary
