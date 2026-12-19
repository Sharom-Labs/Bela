"""Undefined inverse-trig candidates are not zeros of reciprocal functions."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from verified_sympy_bugs import corrected


def equation(lib, kind):
    x = lib.Symbol("x")
    if kind == "csc-positive-product":
        return x, lib.csc(x * lib.Symbol("p", positive=True))
    if kind == "sec-log-quotient":
        return x, lib.sec(
            lib.log(x) / (lib.Float("3.14159", 5) * lib.Symbol("q", rational=True))
        )
    return x, getattr(lib, kind)(x)


@pytest.mark.parametrize(
    "kind", ["csc", "sec", "csc-positive-product", "sec-log-quotient"]
)
def test_reciprocal_trig_has_no_defined_zero(kind):
    x, expression = equation(sympy, kind)
    wrong = ("ok", sympy.srepr(sympy.solveset(expression, x)))
    expected = corrected(("solveset.reciprocal-trig-zero", kind), wrong)
    assert sympy.solveset(expression, x) == sympy.FiniteSet(sympy.nan)
    assert expression.subs(x, sympy.nan) is sympy.nan
    nx, native = equation(sympy_bela, kind)
    assert ("ok", sympy_bela.srepr(sympy_bela.solveset(native, nx))) == expected


@pytest.mark.parametrize("function", ["sin", "cos"])
def test_sine_cosine_zeros_are_not_removed(function):
    def observe(lib):
        x = lib.Symbol("x")
        return lib.srepr(
            lib.solveset(getattr(lib, function)(x), x, lib.Interval(0, lib.pi))
        )

    assert observe(sympy_bela) == observe(sympy)
