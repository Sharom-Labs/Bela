"""Sums with an Order term keep their commutativity through Add.primitive.

`Add.primitive` returns `self._new_rawargs(*terms)`, which inherits the
sum's `is_commutative` (True: Add.flatten classifies terms without their
Order terms). Losing it left `prim/d` undistributed, and the memoized
product then made `cancel` return `(... + O(x**6))/360`.
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "operation",
    ["cancel", "primitive", "as_numer_denom", "factor_terms", "together", "div2"],
)
@pytest.mark.parametrize(
    "source",
    [
        "loggamma(x).series(x)",
        "log(x)/2 + x + O(x**2)",
        "x/2 + O(x**2)",
        "x/2 + Rational(1, 3) + O(x**2)",
        "log(x) + O(x)",
        "x/2 + O(x)",
        "x/3 + y/6 + O(x**3, x, y)",
        "exp(x)/4 + x/2 + O(x**3)",
        "x/2 + O(1/x, (x, oo))",
        "A/2 + x/3 + O(x**2)",
        "log(x)/2 + x/3",
    ],
)
def test_sum_with_order_term(source, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            A=module.Symbol("A", commutative=False),
        )
        try:
            e = eval(source, ns)
            if operation == "cancel":
                result = module.cancel(e)
            elif operation == "factor_terms":
                result = module.factor_terms(e)
            elif operation == "together":
                result = module.together(e)
            elif operation == "div2":
                result = e.primitive()[1] / 2
            else:
                result = getattr(e, operation)()
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        ("test_sum_with_order_term", source, operation),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (source, operation)
