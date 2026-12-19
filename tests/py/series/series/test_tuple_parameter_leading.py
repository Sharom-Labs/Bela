"""TupleArg's elementwise leading terms do not make it an Expr."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "TupleArg()",
        "TupleArg(1)",
        "TupleArg(x)",
        "TupleArg(x+x**2)",
        "TupleArg(x**2,x+1)",
        "TupleArg(TupleArg(x))",
        "Tuple()",
        "Tuple(1)",
        "Tuple(x)",
    ],
)
@pytest.mark.parametrize(
    "operation", ["Order(t,x)", "Order(t)", "t.as_leading_term(x)"]
)
def test_tuple_parameter_leading(source, operation, sympy_reference):
    def run(module):
        ns = public(module)
        if module is sympy:
            from sympy.functions.special.hyper import TupleArg
        else:
            from sympy_bela.sympy.functions.special.hyper import TupleArg
        ns.update(TupleArg=TupleArg, x=module.Symbol("x"))
        try:
            ns["t"] = eval(source, ns)
            return "ok", module.srepr(eval(operation, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = sympy_reference.expected_value(
        (
            "test_tuple_parameter_leading",
            source,
            operation,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (source, operation)


# SymPy asks the parameter lists for an expression's methods here. bela says
# what is missing: hyper has no leading-term rule, and lowergamma(x, 1) has a
# pole at x = 0.
PARAMETER_LIST_CRASHES = {
    ("hyper((x,),(),1)", "f.as_leading_term(x)"): "NotImplementedError",
    ("lowergamma(x,1)", "f.nseries(x,0,3)"): "PoleError",
    ("lowergamma(x,1)", "series(f,x,0,3)"): "PoleError",
}


@pytest.mark.parametrize(
    "source",
    [
        "hyper((x,),(),1)",
        "hyper((1+x,),(),1)",
        "hyper((x,),(),x)",
        "hyper((1,),(),x)",
        "lowergamma(x,1)",
        "uppergamma(x,1)",
    ],
)
@pytest.mark.parametrize(
    "operation", ["f.as_leading_term(x)", "f.nseries(x,0,3)", "series(f,x,0,3)"]
)
def test_tuple_parameter_function_neighbours(source, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), y=module.Symbol("y"))
        try:
            ns["f"] = eval(source, ns)
            return "ok", module.srepr(eval(operation, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_tuple_parameter_function_neighbours",
            source,
            operation,
        ),
        lambda: run(sympy),
    )
    if (source, operation) in PARAMETER_LIST_CRASHES:
        assert expected == ("err", "AttributeError")
        expected = ("err", PARAMETER_LIST_CRASHES[source, operation])
    assert run(sympy_bela) == expected, (source, operation)
