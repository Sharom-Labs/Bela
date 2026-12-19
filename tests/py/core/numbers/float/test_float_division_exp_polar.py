"""Division of a Float by a zero Float raises (mpmath's division), and
`exp_polar` has `ExpBase`'s rationality, power_exp expansion and no
derivative of its own, as in SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Float(0.1)/Float(0.0)",
    "Float(0.1)/S.Zero",
    "S.One/Float(0.0)",
    "Float(0.0)/Float(0.0)",
    "Float(0.1)/0",
    "Float(1.5)/Float(0)",
    "Rational(1, 2)/Float(0.0)",
    "Float(0.0)/0",
    "x/Float(0.0)",
    "diff(exp_polar(x), x)",
    "expand(exp_polar(x + 1))",
    "expand(exp_polar(x + y + 2))",
    "exp_polar(2).is_rational",
    "exp_polar(x).is_rational",
    "exp_polar(0).is_algebraic",
]


def _run(m, case):
    ns = public(m)
    ns.update(x=m.Symbol("x"), y=m.Symbol("y"))
    try:
        r = eval(case, ns)
    except ZeroDivisionError:
        return "ZeroDivisionError"
    return r if r is None or isinstance(r, bool) else m.srepr(r)


@pytest.mark.parametrize("case", CASES)
def test_as_sympy(case):
    assert _run(sympy_bela, case) == _run(sympy, case)
