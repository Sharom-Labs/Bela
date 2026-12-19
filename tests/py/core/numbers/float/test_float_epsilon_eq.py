"""``Float.epsilon_eq``: signature, tolerance types, symbolic results,
Fraction and Decimal inputs and high precision."""

import inspect
from decimal import Decimal
from fractions import Fraction

import mpmath
import numpy
import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_signature():
    assert inspect.signature(sympy_bela.Float.epsilon_eq) == inspect.signature(
        sympy.Float.epsilon_eq
    )


@pytest.mark.parametrize(
    "epsilon",
    [
        Decimal("0.2"),
        mpmath.mpf("0.2"),
        numpy.float32(0.2),
        numpy.float64(0.2),
        numpy.longdouble("0.2"),
        numpy.int64(2),
        "0.20000000000000000000000000001",
        (0, 1, 0),
        (0, "0x1", 0, 1),
    ],
)
def test_numeric_tolerances(epsilon):
    expected = sympy.Float("1.0").epsilon_eq(sympy.Float("1.1"), epsilon)
    result = sympy_bela.Float("1.0").epsilon_eq(sympy_bela.Float("1.1"), epsilon)
    assert str(result) == str(expected)
    assert type(result).__name__ == type(expected).__name__


def test_symbolic_result():
    result = sympy_bela.Float(1).epsilon_eq(sympy_bela.Symbol("x"))
    expected = sympy.Float(1).epsilon_eq(sympy.Symbol("x"))
    assert (
        str(result) == str(expected)
        and type(result).__name__ == type(expected).__name__
    )


def test_existing_fraction_conversion():
    # bela' existing Float constructor also accepts fractions.Fraction;
    # retain that extension rather than narrowing it to SymPy's rejection.
    assert sympy_bela.Float(1).epsilon_eq(sympy_bela.Float("1.1"), Fraction(1, 5)) is sympy_bela.true


def test_high_precision_boundary():
    f = sympy_bela.Float("1.0", 80)
    g = sympy_bela.Float("1.00000000000000000001", 80)
    assert f.epsilon_eq(g, "1e-19") is sympy_bela.true
    assert f.epsilon_eq(g, "1e-21") is sympy_bela.false


@pytest.mark.parametrize("text", ("Infinity", "-Infinity", "NaN"))
def test_decimal_specials(text):
    epsilon = Decimal(text)
    try:
        expected = sympy.Float(1).epsilon_eq(sympy.Float("1.1"), epsilon)
    except (ValueError, TypeError) as error:
        with pytest.raises(type(error), match="Invalid NaN comparison"):
            sympy_bela.Float(1).epsilon_eq(sympy_bela.Float("1.1"), epsilon)
    else:
        assert str(sympy_bela.Float(1).epsilon_eq(sympy_bela.Float("1.1"), epsilon)) == str(
            expected
        )
