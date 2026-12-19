"""Abs derivatives use the complete rewrite(sign), not just Abs substitution."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source,variable",
    [
        ("Abs(p+w**Rational(1,3))", "p"),
        ("Abs(p+w**Rational(1,2))", "p"),
        ("Abs(p+w**Rational(1,4))", "p"),
        ("Abs(p+w**Rational(-1,3))", "p"),
        ("Abs(x/Abs(x))", "x"),
        ("Abs(1+x/Abs(x))", "x"),
        ("Abs(x)", "x"),
        ("Abs(x+I*w)", "x"),
        ("Abs(Heaviside(w)*x)", "x"),
        ("Abs(Heaviside(r)*x)", "x"),
    ],
)
@pytest.mark.parametrize("order", [1, 2])
def test_abs_derivative_full_rewrite(source, variable, order):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            p=module.Symbol("p", positive=True),
            w=module.Symbol("w", nonzero=True),
            r=module.Symbol("r", real=True),
        )
        try:
            return "ok", module.srepr(
                module.diff(eval(source, ns), ns[variable], order)
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (source, variable, order)


def test_absolute_value_of_a_zero_base_survives_exponent_substitution():
    from sympy_bela.sympy import Abs, Rational, Symbol, oo

    r = Symbol("r", real=True)
    magnitude = Abs(0**r)
    assert magnitude.subs(r, Rational(-1, 2)) is oo
    assert magnitude.subs(r, Rational(1, 2)) == 0
    assert magnitude.subs(r, 0) == 1
