"""Real Fibonacci uses size-dependent precision and libmp's Binet order."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "argument",
    [
        "Float('1e-20',5)",
        "Float('1e-20')",
        "Float('1e-20',30)",
        "Float('1e-20',60)",
        "-1/Float('2e10')",
        "1/Float('1e-20')",
        "Float('2e10')+Rational(1,3)",
        "Float('2e10',30)**2",
        "Float('0.5',5)**100",
        "tan(Float('3.14159',60))",
        "Float('0')",
        "Float(1)",
        "Float(-18)",
        "Float(100)",
        "oo",
        "-oo",
        "nan",
        "I/10",
    ],
)
@pytest.mark.parametrize(
    "form", ["fibonacci({a})", "fibonacci({a}).evalf(12)", "1+fibonacci({a})"]
)
def test_fibonacci_working_precision(argument, form):
    source = form.format(a=argument)

    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), source
