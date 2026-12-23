"""manualintegrate's quadratic rules build their expressions in Python's
evaluation order: 2*c*x is (2*c)*x (2*c distributes over a sum c, giving
x*(2*z + 2)) and h = -b/(2*c) negates b before dividing
(x - (-z - 1)/(2*z + 2)): against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from integral_answers import assert_same_or_as_good
from module_namespace import public

CASES = [
    # fuzz findings (wave 3)
    "sqrt((1 + z)*x*(x + 1))",
    "sqrt((z - 7)*Piecewise((12, 1 > x), (x, True))*(2*x + k))",
    # neighbours: ReciprocalSqrtQuadratic, the arcsin/arcsinh forms,
    # SqrtQuadratic and erf/erfi
    "1/sqrt((z + 1)*x**2 + (z + 1)*x + 3)",
    "1/sqrt((r + 1)*x**2 + (r + 1)*x + 3)",
    "1/sqrt(5 - (r**2 + 1)*x**2 + x)",
    "sqrt((z + 2)*x**2 + (z - 1)*x + 1)",
    "x/sqrt((z + 1)*x**2 + x + 1)",
    "exp((z + 1)*x**2 + x)",
    "exp(-(r**2 + 1)*x**2 + 3*x)",
]


@pytest.mark.parametrize("source", CASES)
@pytest.mark.parametrize("method", ["integrate", "manualintegrate"])
def test_manual_quadratic_eval_order(source, method, sympy_reference):
    def namespace(module):
        ns = public(module)
        ns.update(zip("xyz", module.symbols("x y z")))
        ns["r"] = module.Symbol("r", real=True)
        ns["k"] = module.Symbol("k", integer=True)
        return ns

    def outcome(module):
        ns = namespace(module)
        try:
            f = eval(source, ns)
            if method == "integrate":
                result = module.integrate(f, ns["x"])
            else:
                result = __import__(
                    module.__name__ + ".integrals.manualintegrate",
                    fromlist=["manualintegrate"],
                ).manualintegrate(f, ns["x"])
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        ("test_manual_quadratic_eval_order", source, method),
        lambda: outcome(sympy),
    )
    actual = outcome(sympy_bela)
    expected = verified_sympy_bugs.replaced(
        ("test_manual_quadratic_eval_order", source, method), expected, actual
    )
    if method == "integrate":
        ns = namespace(sympy_bela)
        assert_same_or_as_good(eval(source, ns), ns["x"], actual, expected)
    else:
        assert actual == expected
