"""The numerical value of ``exp_polar``: a number on the principal sheet, and
the same ``exp_polar`` on another sheet or where the sheet isn't known, for
which SymPy can raise TypeError."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_display import assert_relational_display

CASES = [
    "exp_polar(n**Rational(1, 3)).evalf()",
    "exp_polar(y**Rational(1, 3)).evalf()",
    "exp_polar(I*y).evalf()",
    "exp_polar(I*p).evalf()",
    "exp_polar(-I*p).evalf()",
    "exp_polar(I*p - 4*I).evalf()",
    "exp_polar(I*oo).evalf()",
    "exp_polar(2 + I).evalf()",
    "exp_polar(4*I).evalf()",
    "exp_polar(-4*I).evalf()",
    "exp_polar(I*pi).evalf()",
    "(fresnels(-k)*exp_polar(n**Rational(1, 3))).evalf(50)",
]


@pytest.mark.parametrize("source", CASES)
def test_exp_polar_evalf(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            y=module.Symbol("y"),
            k=module.Symbol("k", integer=True),
            n=module.Symbol("n", negative=True),
            p=module.Symbol("p", positive=True),
        )
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as e:  # noqa: BLE001 - compare the error
            return "err", type(e).__name__, str(e)

    expected = sympy_reference.expected_value(
        ("test_exp_polar_evalf", source), lambda: run(sympy)
    )
    found = run(sympy_bela)
    if expected[0] == "err":
        assert expected[1] == "TypeError"
        assert found[0] == "ok" and "exp_polar" in found[1]
        return
    assert_relational_display(found, tuple(expected))
