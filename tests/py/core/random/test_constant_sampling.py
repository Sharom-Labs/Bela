"""Constancy sampling preserves bound variables in unevaluated derivatives."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "Derivative(Function('f')(x),x)",
        "Derivative(Function('f')(x,y),x)",
        "Mod(y,Float('0.1',60)**2)",
        "Abs(sqrt(Symbol('A',commutative=False)))",
        "x-x",
        "y",
    ],
)
@pytest.mark.parametrize("wrt", [(), ("x",)])
@pytest.mark.parametrize("simplify", [True, False])
def test_constant_sampling(source, wrt, simplify, sympy_reference):
    def run(M):
        ns = public(M)
        ns.update(x=M.Symbol("x"), y=M.Symbol("y"))
        expr = eval(source, ns)
        return expr.is_constant(*(ns[s] for s in wrt), simplify=simplify)

    expected = sympy_reference.expected_value(
        (
            "test_constant_sampling",
            source,
            wrt,
            simplify,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected
