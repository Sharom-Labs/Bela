"""Verification options do not change plain SymPy signatures."""

import inspect

import sympy_bela.sympy as s


def test_sympy_factor_retains_its_ordinary_call_contract():
    x = s.Symbol("x")
    assert s.factor(x**2 - 1) == (x - 1) * (x + 1)
    assert "verified" not in inspect.signature(s.factor).parameters
