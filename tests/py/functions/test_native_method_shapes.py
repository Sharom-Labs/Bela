"""Function method receivers and return values survive shared-table binding."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.core.function import ArgumentIndexError


def test_eval_returns_none_not_an_application():
    x = s.Symbol("x")
    assert s.sin.eval(x) is None
    assert s.sin.eval(s.Integer(0)) == 0
    assert s.log.eval(arg=s.Integer(1)) == 0


def test_fdiff_invalid_argument_index():
    x = s.Symbol("x")
    for index in (0, 2, -1):
        with pytest.raises(ArgumentIndexError):
            s.sin(x).fdiff(index)
    assert s.sin(x).fdiff(argindex=1) == s.cos(x)


def test_static_taylor_and_real_imag():
    x = s.Symbol("x")
    assert s.sin.taylor_term(n=3, x=x) == -(x**3) / 6
    assert s.sin(x).as_real_imag(deep=False) == (
        s.sin(s.re(x)) * s.cosh(s.im(x)),
        s.cos(s.re(x)) * s.sinh(s.im(x)),
    )


def test_heaviside_optional_value():
    x = s.Symbol("x")
    assert s.Heaviside(x).fdiff() == s.DiracDelta(x)
    assert s.Heaviside.eval(s.Integer(0)) == s.Rational(1, 2)
