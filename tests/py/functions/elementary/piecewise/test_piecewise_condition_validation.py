"""Internal reconstruction validates ExprCondPair, like its public constructor."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "piecewise",
    [
        "Piecewise((x,x),(0,True))",
        "Piecewise((2,x),(x,True))",
        "Piecewise((x,x>0),(0,True))",
        "Piecewise((x,Eq(x,0)),(0,True))",
        "Piecewise((x,True))",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "polylog(2,{p})",
        "({p}).is_constant()",
        "({p}).subs(x,2*y)",
        "({p}).xreplace({{x:2*y}})",
        "({p}).subs(x,0)",
        "({p}).subs(x,1)",
    ],
)
def test_piecewise_condition_validation(piecewise, operation):
    source = operation.format(p=piecewise)

    def run(module):
        namespace = public(module)
        namespace.update(x=module.Symbol("x"), y=module.Symbol("y"))
        try:
            return module.srepr(eval(source, namespace))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, str(error)

    expected = run(sympy)
    assert run(sympy_bela) == expected
    assert run(sympy_bela) == expected


@pytest.mark.parametrize(
    "condition", ["isinf(x)", "isnan(x)", "Not(isinf(x))", "isinf(x) & (x > 0)"]
)
@pytest.mark.parametrize(
    "operation",
    [
        "Piecewise((7.0, {c}), (3.0, True))",
        "Piecewise((7.0*sign(x), {c}), (3.0, True)).subs(x, y)",
        "[lambdify(x, Piecewise((7.0, {c}), (3.0, True)), 'math')(v) for v in (float('inf'), 42.0)]",
    ],
)
def test_codegen_boolean_function_conditions(condition, operation):
    """codegen's isnan and isinf are BooleanFunctions, valid conditions."""
    source = operation.format(c=condition)

    def run(module):
        namespace = public(module)
        cfunctions = importlib.import_module(module.__name__ + ".codegen.cfunctions")
        namespace.update(isinf=cfunctions.isinf, isnan=cfunctions.isnan)
        namespace.update(x=module.Symbol("x"), y=module.Symbol("y"))
        try:
            result = eval(source, namespace)
            return result if isinstance(result, list) else module.srepr(result)
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
