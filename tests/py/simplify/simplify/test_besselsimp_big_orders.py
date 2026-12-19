"""Integer-class Bessel expansion must not narrow the order to i64."""

import module_namespace
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_cache import source_digest


@pytest.mark.parametrize("family", ["besselj", "bessely", "besseli", "besselk"])
@pytest.mark.parametrize(
    "order", ["2**63", "2**64+1", "-2**64-1", "2", "3", "Rational(5,2)"]
)
@pytest.mark.parametrize(
    "operation",
    [
        "besselsimp(f+1)",
        "simplify(f-1)",
        "f.equals(1)",
        "polylog(2,f)",
    ],
)
def test_besselsimp_big_orders(family, order, operation, sympy_reference):
    def run(module):
        ns = public(module)
        try:
            ns["f"] = getattr(module, family)(eval(order, ns), module.Symbol("x"))
            value = eval(operation, ns)
            return "ok", module.srepr(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        [[family, order, operation], source_digest(module_namespace)],
        lambda: run(sympy),
        is_error=lambda value: value[0] == "err",
    )
    assert run(sympy_bela) == expected
