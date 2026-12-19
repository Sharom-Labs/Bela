"""Carry hypergeometric convergence failures through the numeric dispatcher."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("function", ["chebyshevt", "chebyshevu"])
@pytest.mark.parametrize(
    "degree",
    [
        "Float('2e10')",
        "Float('2e10',5)",
        "Float('1.0')",
        "Float('0.0')",
        "Float('-1.0')",
    ],
)
@pytest.mark.parametrize(
    "argument", ["Float('-0.0')", "Float('0.1',5)", "Float('1.0')"]
)
def test_orthopoly_no_convergence(function, degree, argument, sympy_reference):
    def run(module, order=degree):
        try:
            return module.srepr(
                eval(f"{function}({order},{argument})", public(module))
            )
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    # SymPy 1.14 raises TypeError for chebyshevu at the Float order -1.0 (it
    # negates the None of a non-Integer order); U_(-1) = 0 as at the Integer
    # (docs/known-differences/constructors-give-wrong-values-at-exceptional-numbers.md).
    order = "-1" if (function, degree) == ("chebyshevu", "Float('-1.0')") else degree
    expected = sympy_reference.expected_value(
        (function, order, argument), lambda: run(sympy, order)
    )
    assert run(sympy_bela) == expected
