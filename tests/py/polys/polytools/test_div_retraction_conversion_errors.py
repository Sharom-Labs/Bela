"""Poly.div catches CoercionFailed only, after formatting its element."""

import sys

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


def outcome(module, source):
    ns = public(module)
    ns.update(x=module.Symbol("x"), t=module.Symbol("t"))
    try:
        # Inspect only the domain/boolean, so printing a returned coefficient
        # cannot disguise an incorrectly swallowed conversion exception.
        return "ok", str(eval(source, ns))
    except Exception as error:  # noqa: BLE001 - compare the error
        return "err", type(error).__name__


@pytest.mark.parametrize("domain", ["ZZ[t]", "QQ[t]"])
@pytest.mark.parametrize("digits", [100, 1000, 5000])
@pytest.mark.parametrize("limit", [640, 4300, 0])
def test_div_retraction_formatting_error(domain, digits, limit):
    previous = sys.get_int_max_str_digits()
    try:
        sys.set_int_max_str_digits(limit)
        source = (
            f"Poly(10**{digits}*x,x,domain='{domain}').div("
            f"Poly(t,x,domain='{domain}'))[0].domain"
        )
        assert outcome(sympy_bela, source) == outcome(sympy, source)
        assert outcome(sympy_bela, "Poly(x,x).div(Poly(2*x,x))[0].domain") == ("ok", "QQ")
    finally:
        sys.set_int_max_str_digits(previous)


@pytest.mark.parametrize("base", ["Rational(7,3)", "Rational(2,3)"])
@pytest.mark.parametrize("argument", [8, 9, 10])
def test_apart_constant_power_retraction(base, argument):
    previous = sys.get_int_max_str_digits()
    try:
        sys.set_int_max_str_digits(4300)
        source = f"apart(({base})**frac(exp({argument})),x).has(x)"
        assert outcome(sympy_bela, source) == outcome(sympy, source)
    finally:
        sys.set_int_max_str_digits(previous)
