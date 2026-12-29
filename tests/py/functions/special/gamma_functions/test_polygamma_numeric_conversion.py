"""Polygamma at nonfinite arguments: SymPy's values, and no error where an
argument has no number."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from numeric_failures import same_unless_numeric_failure


@pytest.mark.parametrize("order", ["0", "1", "zoo"])
@pytest.mark.parametrize("argument", ["zoo", "oo", "-oo", "nan", "0", "1", "-1", "I"])
@pytest.mark.parametrize(
    "operation",
    [
        "({e}).evalf()",
        "({e}).is_comparable",
        "Le(0,{e})",
        "Eq(0,{e})",
        "cos({e})",
    ],
)
def test_polygamma_numeric_conversion(order, argument, operation):
    source = operation.format(e=f"polygamma({order},{argument})")

    def run(module):
        try:
            return module.srepr(eval(source, public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    if operation == "Eq(0,{e})" and (
        argument == "zoo"
        or argument == "-oo"
        and order != "0"
        or order == "zoo"
        and argument in ("1", "I")
    ):
        # Constructing a relation is not a request to numerically evaluate
        # an undefined argument or order.
        reference = f"Eq(0,polygamma({order},{argument}),evaluate=False)"
        assert run(sympy_bela) == sympy.srepr(eval(reference, public(sympy)))
    else:
        assert same_unless_numeric_failure(
            run(sympy_bela), run(sympy), evaluated="evalf" in operation
        )
