"""lambdarepr honours a Symbol subclass's own _lambdacode hook."""

import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.printing.lambdarepr import lambdarepr


def test_expression_print_hook():
    class Custom(sympy_bela.Symbol):
        def _lambdacode(self, printer):
            return "from_hook"

    assert lambdarepr(Custom("x")) == "from_hook"
