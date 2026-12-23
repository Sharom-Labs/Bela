"""Canonical coefficients distinguish Boolean flags from Boolean ancestry."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "condition",
    [
        "Eq(Le(0,x),x)",
        "Ne(Le(0,x),x)",
        "Eq(Ge(x,0),2*x+3)",
        "Eq(Lt(x,y),x+Rational(1,2))",
        "Eq(Eq(x,y),x)",
        "Eq(Contains(x,S.Reals,evaluate=False),x)",
        "Eq(And(x>0,x<2),x)",
        "Eq(Or(x<0,x>2),x)",
        "Eq(S.true,x)",
        "Eq(S.false,x)",
        "x < Rational(1,2)",
        "2*x+3 < 0",
    ],
)
@pytest.mark.parametrize("evaluate", [False, True])
def test_same_as_reference(condition, evaluate):
    def run(M):
        ns = public(M)
        ns.update(x=M.Symbol("x"), y=M.Symbol("y"))
        try:
            c = eval(condition, ns)
            result = M.Piecewise((0, c), (ns["x"], True), evaluate=evaluate)
            return "ok", M.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the complete error
            return "err", type(error).__name__, str(error), repr(error.args)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(("point", "branch"), [(0.57 + 0.125j, 1), (-0.57 + 0.125j, 2)])
def test_numeric_magnitude_condition_after_complex_substitution(point, branch):
    m = sympy_bela
    x = m.Symbol("x")
    p = m.Piecewise((1, 1 < m.Abs(x**3 + 1)), (2, True))
    assert p.subs(x, point) == branch
