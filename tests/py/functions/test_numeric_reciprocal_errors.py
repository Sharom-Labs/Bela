"""Mpmath reciprocal wrappers preserve division failures and inverse zero cases."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

FUNCTIONS = [
    "cot",
    "coth",
    "sec",
    "csc",
    "sech",
    "csch",
    "acot",
    "acoth",
    "asec",
    "acsc",
    "asech",
    "acsch",
]
ARGUMENTS = ["0", "rf(0,Rational(7,3))", "sin(0,evaluate=False)", "Rational(1,3)"]


def run(module, function, argument, operation):
    env = public(module)
    try:
        value = getattr(module, function)(eval(argument, env), evaluate=False)
        if operation.startswith("evalf"):
            result = value.evalf(int(operation.split(":")[1]))
        elif operation.startswith("_eval_evalf"):
            result = value._eval_evalf(int(operation.split(":")[1]))
        else:
            result = getattr(value, operation)
        return "ok", module.srepr(result)
    except Exception as error:  # noqa: BLE001 - compare the error
        return "err", type(error).__name__, str(error), repr(error.args)


@pytest.mark.parametrize("function", FUNCTIONS)
@pytest.mark.parametrize("argument", ARGUMENTS)
@pytest.mark.parametrize("operation", ["evalf:2", "evalf:15", "_eval_evalf:53"])
def test_reciprocal_numeric_errors(function, argument, operation):
    assert run(sympy_bela, function, argument, operation) == run(
        sympy, function, argument, operation
    )


@pytest.mark.parametrize(
    "operation", ["is_zero", "is_infinite", "is_extended_positive", "is_finite"]
)
def test_coth_numeric_zero_assumptions(operation):
    assert run(sympy_bela, "coth", "rf(0,Rational(7,3))", operation) == run(
        sympy, "coth", "rf(0,Rational(7,3))", operation
    )


def test_failed_raw_evalf_does_not_poison_a_later_call():
    for module in [sympy, sympy_bela]:
        value = module.coth(module.rf(0, module.Rational(7, 3)), evaluate=False)
        for _ in range(2):
            with pytest.raises(ZeroDivisionError) as failure:
                value._eval_evalf(53)
            assert failure.value.args == ()
            good = module.sech(0, evaluate=False)._eval_evalf(53)
            assert module.srepr(good) == "Float('1.0', precision=53)"
