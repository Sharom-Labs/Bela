"""Native power/product and identity-preserving integral-fraction tuples."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

pytest.importorskip("lark")


def transformer(lib):
    return importlib.import_module(
        f"{lib.__name__}.parsing.latex.lark.transformer"
    ).TransformToSymPyExpr()


def test_fraction_returns_original_variable():
    value = transformer(sympy_bela)
    x = sympy_bela.Symbol("x")
    marker = object()
    result = value.special_fraction(["frac", (x, marker), x**2])
    assert result[0] == 1 / x and result[1] is marker


def test_unevaluated_fraction_retains_constructor_semantics():
    x = sympy_bela.Symbol("x")
    y = sympy.Symbol("x")
    with sympy_bela.evaluate(False):
        actual = transformer(sympy_bela).special_fraction(["frac", (x, x), x**2])
    with sympy.evaluate(False):
        expected = transformer(sympy).special_fraction(["frac", (y, y), y**2])
    assert str(actual) == str(expected)


def test_integral_bounds_validation_and_error_prefix():
    from sympy.parsing.latex.errors import LaTeXParsingError

    ours, expected = transformer(sympy_bela), transformer(sympy)
    for data in [
        ["int", "d", "x"],
        ["int", "_", 0, "x"],
        ["int", "_", None, "d", "x"],
        ["int", "_"],
    ]:
        try:
            answer = expected.normal_integral(data)
        except (LaTeXParsingError, IndexError, ValueError) as error:
            with pytest.raises(Exception) as actual:
                ours.normal_integral(data)
            assert type(actual.value).__name__ == type(error).__name__
            assert str(actual.value) == str(error)
        else:
            assert str(ours.normal_integral(data)) == str(answer)
