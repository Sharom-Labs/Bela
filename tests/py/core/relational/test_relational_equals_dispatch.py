"""Relational zero proofs must not sample invalid function parameters."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_parameter_adoptions import relational_parameter_expected


@pytest.mark.parametrize(
    "function",
    [
        "assoc_legendre(x,1,2)",
        "assoc_legendre(x+1,1,2)",
        "assoc_legendre(x,0,1)",
        "assoc_legendre(x,1,0)",
        "hermite(x,1)",
        "chebyshevt(x,0)",
        "x**2",
        "sin(x)",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "Ne(x,{f}).simplify()",
        "Eq(x,{f}).simplify()",
        "polylog(2,Piecewise((0,Ne(x,{f})),(1,True)))",
    ],
)
def test_relational_equals_dispatch(function, operation, sympy_reference):
    if function == "assoc_legendre(x+1,1,2)" and operation.startswith("polylog"):
        pytest.skip("SymPy itself times out in a bounded four-second subprocess check")
    source = operation.format(f=function)

    def run(module):
        namespace = public(module)
        namespace["x"] = module.Symbol("x")
        try:
            return module.srepr(eval(source, namespace))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    expected = sympy_reference.expected_value(
        (
            "test_relational_equals_dispatch",
            function,
            operation,
        ),
        lambda: run(sympy),
    )
    # #30589 safety subset: three formerly crashing accepted symbolic calls.
    expected = relational_parameter_expected((function, operation), expected)
    assert run(sympy_bela) == expected
