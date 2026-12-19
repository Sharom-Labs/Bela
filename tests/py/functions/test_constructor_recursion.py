"""Function recursion limits report exceptions, not truncated rewrites."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "argument",
    [
        "-1-A",
        "-A-x",
        "A-1",
        "-1-x",
        "-2-A",
        "-I-A",
        "A+x",
        "-A",
        "-1-B",
    ],
)
@pytest.mark.parametrize(
    "function", ["sin", "cos", "tan", "cot", "sinh", "cosh", "csch", "Abs"]
)
def test_function_constructor_recursion(function, argument):
    source = f"{function}({argument})"

    def run(module):
        namespace = public(module)
        namespace.update(
            x=module.Symbol("x"),
            A=module.Symbol("A", commutative=False),
            B=module.Symbol("B", commutative=False),
        )
        try:
            return module.srepr(eval(source, namespace))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__

    expected = run(sympy)
    assert run(sympy_bela) == expected
    assert run(sympy_bela) == expected
