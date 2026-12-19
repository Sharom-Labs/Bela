"""Free-symbol-free Basic parameter containers are not numeric Expr args."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "Tuple()",
        "Tuple(1)",
        "TupleArg(1)",
        "TupleArg(TupleArg(1))",
        "hyper((1,),(),1)",
        "hyper((2,),(),1)",
        "hyper((-1,),(),1)",
        "hyper((1,),(),0)",
        "hyper((1,),(),Rational(1,2))",
        "hyper((1,1),(2,),Rational(1,2))",
        "hyper((x,),(),1)",
        "meijerg(((),()),((1,),()),1)",
        "sin(1)",
        "exp(1)",
        "F(1)",
        "F(Tuple(1))",
    ],
)
@pytest.mark.parametrize(
    "fact", ["is_number", "is_finite", "is_extended_positive", "is_zero"]
)
def test_numeric_tuple_arguments(source, fact):
    def run(module):
        ns = public(module)
        if module is sympy:
            from sympy.functions.special.hyper import TupleArg
        else:
            from sympy_bela.sympy.functions.special.hyper import TupleArg
        ns.update(TupleArg=TupleArg, x=module.Symbol("x"), F=module.Function("F"))
        try:
            return "ok", getattr(eval(source, ns), fact)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (source, fact)
