"""_unevaluated_Mul has Basic.compare order, not evaluated Mul order."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "(zoo,x)",
        "(x,zoo)",
        "(oo,x)",
        "(-oo,x)",
        "(nan,x)",
        "(Float(1),x)",
        "(Float(2),x,Float(3))",
        "(Integer(2),x,Integer(3),y)",
        "(Mul(zoo,x,evaluate=False),y)",
        "(Mul(x,y,evaluate=False),zoo)",
        "(A,x,B,y)",
        "(A,Mul(B,x,evaluate=False),y)",
        "(I,x,I,y)",
        "(Integer(-2),x,Integer(-3))",
        "()",
        "(x,)",
    ],
)
def test_unevaluated_product_order(source):
    def run(module):
        ns = public(module)
        ns.update(zip(("x", "y", "A", "B"), module.symbols("x y A B")))
        ns.update(
            A=module.Symbol("A", commutative=False),
            B=module.Symbol("B", commutative=False),
        )
        args = eval(source, ns)
        fun = importlib.import_module(module.__name__ + ".core.mul")._unevaluated_Mul
        result = fun(*args)
        return tuple(module.srepr(a) for a in result.args), result == module.Mul(*args)

    assert run(sympy_bela) == run(sympy), source
