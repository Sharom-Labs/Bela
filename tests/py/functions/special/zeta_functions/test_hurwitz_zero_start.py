"""The optimized Hurwitz sum must retain mpmath's zero-start behavior."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("order", ["I", "2*I", "1+I", "-1+I", "Rational(1,2)+I"])
@pytest.mark.parametrize("precision", [15, 30])
@pytest.mark.parametrize(
    "operation",
    [
        "sin(z)",
        "cos(z)",
        "z.is_zero",
        "z.evalf(15)",
        "z._eval_evalf(2)",
        # Reduced campaign-4 construction: the numeric probe is incidental.
        (
            "(exp(asinh(Float('0.5',30)))+sin(z))*"
            "Min((x+y)**-2,bessely(sin(Rational(2,3)),-Float('2.5',30)/x))"
        ),
    ],
)
def test_hurwitz_zero_start(order, precision, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns["x"], ns["y"] = module.symbols("x y")
        ns["z"] = module.zeta(eval(order, ns), module.Float("0.0", precision))
        try:
            result = eval(operation, ns)
        except (ValueError, ZeroDivisionError) as error:
            return type(error).__name__, str(error)
        if result is None or isinstance(result, bool):
            return result
        return module.srepr(result)

    expected = sympy_reference.expected_value(
        ("hurwitz_zero_start", order, precision, operation), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected
