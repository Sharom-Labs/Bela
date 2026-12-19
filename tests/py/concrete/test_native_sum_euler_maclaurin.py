"""Caller ordering and symbolic stopping in Euler–Maclaurin summation."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_signature_and_documentation():
    actual = sympy_bela.Sum.euler_maclaurin
    expected = sympy.Sum.euler_maclaurin
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))
    assert inspect.cleandoc(actual.__doc__) == inspect.cleandoc(expected.__doc__)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_symbolic_epsilon_stops_before_truth_conversion(lib):
    k, eps = lib.symbols("k eps")
    assert lib.Sum(1 / k, (k, 1, 5)).euler_maclaurin(m=1, eps=eps) == (1, 0)
