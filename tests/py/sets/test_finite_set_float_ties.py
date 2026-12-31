"""Canonical-key traversal order matters for unordered Float sort keys."""

import itertools

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "precisions",
    list(itertools.permutations([5, 15, 30], 2))
    + list(itertools.permutations([5, 15, 30])),
)
@pytest.mark.parametrize("value", ["0.0", "1.0", "-1.0", "2.0", "-3.0", "0.125"])
@pytest.mark.parametrize("evaluate", [True, False])
def test_float_ties(precisions, value, evaluate):
    def run(module):
        result = module.FiniteSet(
            *(module.Float(value, p) for p in precisions), evaluate=evaluate
        )
        return (
            module.srepr(result),
            str(result),
            module.latex(result),
            tuple(module.srepr(a) for a in result.args),
        )

    assert run(sympy_bela) == run(sympy)


def test_equal_exact_and_decimal_numbers_are_printed_in_place():
    from sympy_bela.sympy import FiniteSet, Float, Integer, latex, pretty, srepr

    one = FiniteSet(Integer(1), Float(1.0))
    assert str(one) == "{1.0, 1}"
    assert latex(one) == r"\left\{1.0, 1\right\}"
    assert pretty(one) == "{1.0, 1}"
    assert srepr(one).startswith("FiniteSet(Float(")
