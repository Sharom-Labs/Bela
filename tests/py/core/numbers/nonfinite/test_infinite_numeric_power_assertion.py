"""Preserve the upstream numeric-power reduction assertion (not a Rust panic)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        'sqrt(-oo*Symbol("k",integer=True)**2)',
        '(-oo*Abs(Symbol("x")))**Rational(3,2)',
        'sqrt(-oo*Abs(Symbol("x")))',
        'sqrt(oo*Abs(Symbol("x")))',
        '(-oo*Abs(Symbol("x")))**2',
        '(-oo*Abs(Symbol("x")))**Rational(2,3)',
        '(-oo*Abs(Symbol("x")))**Rational(-1,2)',
        "sqrt(-oo)",
        'sqrt(-2*Abs(Symbol("x")))',
    ],
)
def test_infinite_numeric_power_assertion(source):
    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), source
