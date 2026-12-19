"""Unknown commutativity is not a polynomial generator for term ordering."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("boolean", ["true", "false"])
@pytest.mark.parametrize("constant", [-1, 1, 3])
def test_boolean_piecewise_order_matches_live_reference(boolean, constant):
    def run(module):
        p = module.Symbol("p", positive=True)
        expression = module.Integer(constant) - module.Piecewise(
            (0, p), (getattr(module.S, boolean), True)
        )
        return (
            module.srepr(expression),
            module.srepr(module.apart(expression, module.Symbol("x"))),
            [module.srepr(v) for v in expression.as_ordered_terms()],
            str(expression.as_terms()),
        )

    assert run(sympy_bela) == run(sympy)
