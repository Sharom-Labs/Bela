"""Powers of an infinity times a factor of known sign, for some of which SymPy
raises AssertionError."""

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

    found, expected = run(sympy_bela), run(sympy)
    if expected[:2] == ("err", "AssertionError"):
        assert found[0] == "ok"
        # The same power with a number for the symbol.
        at = {sympy_bela.Symbol("x"): 2, sympy_bela.Symbol("k", integer=True): 2}
        number = source.replace('Symbol("x")', "Integer(2)")
        number = number.replace('Symbol("k",integer=True)', "Integer(2)")
        names = public(sympy_bela)
        assert eval(source, names).subs(at) == eval(number, names)
        return
    assert found == expected, source
