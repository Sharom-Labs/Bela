"""``exp_polar._eval_evalf``: ``bad = (i <= -pi or i > pi)`` is caught
only while it is computed; ``or`` returns an undecided ``i > pi`` as it
is, and ``if bad:`` then raises TypeError."""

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
    assert_relational_display(run(sympy_bela), tuple(expected))
