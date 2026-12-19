"""Relational simplification uses AccumBounds' overloaded subtraction."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "(AccumBounds(-oo,oo),r)",
        "(r,AccumBounds(-oo,oo))",
        "(AccumBounds(-1,1),r)",
        "(AccumBounds(-oo,0),k)",
        "(AccumBounds(0,oo),k)",
        "(AccumBounds(-1,1),x)",
    ],
)
@pytest.mark.parametrize("relation", ["Eq", "Ne", "Lt", "Le", "Gt", "Ge"])
@pytest.mark.parametrize("operation", ["simplify", "simplify_logic"])
def test_relational_accumbounds_arithmetic(source, relation, operation):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            r=module.Symbol("r", real=True),
            k=module.Symbol("k", integer=True),
        )
        try:
            expr = getattr(module, relation)(*eval(source, ns))
            return "ok", module.srepr(getattr(module, operation)(expr))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (source, relation, operation)
