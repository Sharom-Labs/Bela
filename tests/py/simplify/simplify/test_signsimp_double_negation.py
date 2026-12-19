"""signsimp's `-(-x)` renormalization, decided without building `-(-x)`
when it is `x` itself, must keep SymPy's results (srepr) exactly."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

SOURCES = [
    "-x*(y - z)",
    "x*(y - z)",
    "-2*x*y + 3*z",
    "Mul(-1, x, y, evaluate=False)",
    "Mul(-1, -1, x, evaluate=False)",
    "Mul(2, -1, x, evaluate=False)",
    "Mul(x, -1, evaluate=False)",
    "Mul(S(1), S(-1), x - y, evaluate=False)",
    "Mul(-1, x - y, evaluate=False) + z",
    "Mul(Rational(-1, 2), x + y, evaluate=False)",
    "Float(-1.5)*x*y",
    "Mul(Float(-1.5), Float(2.0), x, evaluate=False)",
    "Mul(Float(-1.0), x, evaluate=False) - y",
    "Mul(-2, zoo, x, evaluate=False)",
    "Mul(zoo, x, evaluate=False) - y",
    "-oo*x*(y - z)",
    "Mul(-1, oo, x - y, evaluate=False)",
    "-I*x*(y - 1)",
    "Mul(-1, I, x, evaluate=False) + y",
    "-sqrt(2)*x/(y - z)",
    "sin(-x*(y - z))*Mul(-3, y, evaluate=False)",
    "(-x - y)*(z - x)/(Mul(-1, y - x, evaluate=False))",
    "Mul(-3, Pow(x - y, -1, evaluate=False), evaluate=False)",
    "exp(-x*y)*(-z + x)**2",
]


@pytest.mark.parametrize("source", SOURCES)
@pytest.mark.parametrize("evaluate", [True, False])
def test_signsimp_double_negation(source, evaluate):

    def run(module):
        ns = public(module)
        ns.update(zip(("x", "y", "z"), module.symbols("x y z")))
        try:
            return "ok", module.srepr(
                module.signsimp(eval(source, ns), evaluate=evaluate)
            )
        except Exception as error:  # noqa: BLE001
            return "error", type(error).__name__

    assert run(sympy_bela) == run(sympy)
