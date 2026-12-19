"""Caught errors from equality probes must not escape into Function.eval."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

MOD_ARGUMENTS = ["Mod(1,x/z)", "Mod(2,x/z)", "Mod(1,x)"]
PIECEWISE_ARGUMENTS = ["Piecewise((0,p*x>0),(w,True))", "Piecewise((0,x>0),(w,True))"]


# A Piecewise's .equals() answer can depend on the oracle's random draws;
# its polylog constructor is independent of whether equals returns None
# or False. Compare that stable, exact result rather than a random proof.
@pytest.mark.parametrize(
    "argument,operation",
    [
        (a, op)
        for a in MOD_ARGUMENTS
        for op in ["a.equals(1)", "polylog(2,a)", "polylog(3,a)"]
    ]
    + [(a, op) for a in PIECEWISE_ARGUMENTS for op in ["polylog(2,a)", "polylog(3,a)"]],
)
def test_equality_failed_samples(argument, operation, sympy_reference):
    def run(module):
        env = public(module)
        env.update(
            x=module.Symbol("x"),
            z=module.Symbol("z"),
            p=module.Symbol("p", positive=True),
            w=module.Symbol("w", nonzero=True),
        )
        env["a"] = eval(argument, env)
        try:
            value = eval(operation, env)
            return (
                repr(value)
                if value is None or isinstance(value, bool)
                else module.srepr(value)
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    expected = sympy_reference.expected_value(
        (
            "test_equality_failed_samples",
            argument,
            operation,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (argument, operation)
