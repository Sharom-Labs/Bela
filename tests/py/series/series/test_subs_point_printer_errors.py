"""Subs names points through StrPrinter, including its failing comparisons."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "str(Mul(nan,exp_polar(-1),evaluate=False))",
        "sstr(Mul(nan,exp_polar(-1),evaluate=False))",
        "Subs(x,x,Mul(nan,exp_polar(-1),evaluate=False))",
        "Subs(x,x,Mul(nan,x,evaluate=False))",
        "Subs(x,x,Mul(nan,x,2,evaluate=False))",
        "Subs(x,x,nan)",
    ],
)
def test_subs_point_printer_errors(source):
    def outcome(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            value = eval(source, ns)
            return "ok", value if isinstance(value, str) else module.srepr(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    expected = outcome(sympy)
    if source == "Subs(x,x,Mul(nan,x,2,evaluate=False))":
        assert expected == (
            "err",
            "TypeError",
            "Invalid NaN comparison",
            "('Invalid NaN comparison',)",
        )
        # A held substitution need not order NaNs. Certify the unchanged
        # input point structurally, while retaining the 1.14 srepr convention
        # (pinned master's different factor printing is a separate retarget).
        x = sympy_bela.Symbol("x")
        point = sympy_bela.Mul(sympy_bela.nan, x, 2, evaluate=False)
        held = sympy_bela.Subs(x, x, point)
        assert held.expr == x
        assert held.variables == (x,)
        assert held.point == (point,)
        assert point.args == (sympy_bela.nan, x, sympy_bela.Integer(2))
        expected = (
            "ok",
            "Subs(Symbol('x'), Tuple(Symbol('x')), Tuple(Mul(nan, Integer(2), Symbol('x'))))",
        )
    assert outcome(sympy_bela) == expected


def test_limit_of_a_function_at_the_limit_of_its_order():
    # SymPy raises "Invalid NaN comparison"; polygamma(0, 1) = -EulerGamma.
    x = sympy_bela.Symbol("x")
    expression = sympy_bela.polygamma(sympy_bela.exp_polar(x - 1), 1)
    assert sympy_bela.limit(expression, x, -sympy_bela.oo) == -sympy_bela.EulerGamma
