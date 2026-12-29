"""Undefined numerical differences cannot certify nonconstant functions."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("function", ["besselj", "bessely"])
def test_undefined_bessel_samples_do_not_raise(function):
    # SymPy lets mpmath's errors out of all three.
    m = sympy_bela
    f = getattr(m, function)
    r = m.Symbol("r", real=True)
    assert f(m.zoo, 1).equals(f(m.nan, 1)) is None
    # From the derivative, which is not zero as written.
    assert f(r / 0, 1).is_constant() is False
    assert m.solve(f(r / 0, 1), m.Symbol("x")) == []


@pytest.mark.parametrize("module", [sympy, sympy_bela])
def test_finite_equality_and_atomic_nan_contracts_are_unchanged(module):
    assert module.sqrt(2).equals(module.sqrt(3)) is False
    assert (module.Rational(1, 3) + module.Rational(1, 6)).equals(module.S.Half)
    assert module.nan.equals(0) is False
