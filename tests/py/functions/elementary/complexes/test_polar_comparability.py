"""Polar classes shadow numeric comparability, even on real arguments."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("value", ["0", "1", "-1", "2*pi", "I", "oo", "zoo", "x"])
@pytest.mark.parametrize(
    "polar",
    [
        "exp_polar({v})",
        "polar_lift({v},evaluate=False)",
        "principal_branch({v},2*pi,evaluate=False)",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "Min(0,{p})",
        "Max(0,{p})",
        "Min(x,{p})",
        "Max(x,{p})",
        "Float(1)<({p})",
    ],
)
def test_polar_comparability(value, polar, operation):
    source = operation.format(p=polar.format(v=value))

    def run(module):
        namespace = public(module)
        namespace["x"] = module.Symbol("x")
        try:
            return module.srepr(eval(source, namespace))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "value", ["0", "1", "-1", "I", "oo", "zoo", "exp_polar(3*pi*I)", "exp_polar(-pi*I)"]
)
@pytest.mark.parametrize("period", ["pi", "2*pi", "oo"])
@pytest.mark.parametrize("function", ["periodic_argument", "principal_branch"])
def test_polar_numeric_overrides(value, period, function):
    source = f"{function}({value},{period},evaluate=False).evalf(10)"

    def run(module):
        namespace = public(module)
        namespace["x"] = module.Symbol("x")
        try:
            return module.srepr(eval(source, namespace))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
