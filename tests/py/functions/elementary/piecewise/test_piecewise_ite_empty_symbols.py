"""An undecided condition without a symbol covers no values; SymPy ends with a KeyError."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Piecewise((Integer(0), Ge(Piecewise((Integer(0), Eq(hermite(I, Integer(0)), Integer(0))), ((z + p), True)), (((x/Float('-0.0')) - (Integer(-1) + Integer(1) + r)) + ((-y)*(x + x))))), ((((Integer(-7) + Integer(12) + Integer(0))*Rational(1, 2))*(exp(Rational(-5, 6)))**(Integer(3))), True))",
    "Piecewise((Integer(0), Piecewise((Integer(1), Ne(Float('2.0e+10'), lowergamma(Rational(1, 3), Integer(-7)))), ((Integer(3)*x), True))), ((((x*y) + (z)**(Rational(-1, 2)))*((Integer(-1)*e)*(-r))), True))",
    "Piecewise((true, Eq(hermite(I,0),0)), (false, True)).rewrite(ITE)",
    "Piecewise((true, Eq(x,0)), (false,True)).rewrite(ITE)",
    "Piecewise((true,True)).rewrite(ITE)",
]


@pytest.mark.parametrize("source", CASES)
def test_piecewise_ite_empty_symbols(source):
    def run(module):
        ns = public(module)
        ns.update({name: module.Symbol(name) for name in ["x", "y", "z"]})
        ns.update(
            p=module.Symbol("p", positive=True),
            r=module.Symbol("r", real=True),
            e=module.Symbol("e", even=True),
        )
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    answer, expected = run(sympy_bela), run(sympy)
    if expected == ("err", "KeyError", "'pop from an empty set'"):
        # A TypeError where the condition isn't a Boolean.
        assert answer[0] == "ok" or "Expecting Boolean" in answer[-1]
    else:
        assert answer == expected
