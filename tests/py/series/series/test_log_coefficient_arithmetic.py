"""Log nseries uses coefficient/reflected arithmetic, not raw constructors."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


def run(module, argument, order, direction, explicit_log):
    env = public(module)
    x = env["x"] = module.Symbol("x")
    try:
        result = module.log(eval(argument, env)).nseries(
            x,
            0,
            order,
            cdir=direction,
            logx=module.Symbol("L") if explicit_log else None,
        )
        return "ok", module.srepr(result)
    except Exception as error:  # noqa: BLE001 - compare the error
        return "err", type(error).__name__, str(error), repr(error.args)


@pytest.mark.parametrize(
    "argument",
    [
        "tan(log(x))",
        "cot(log(x))",
        "sin(log(x))",
        "cos(log(x))",
        "sin(1/x)",
        "cos(1/x)",
        "tan(1/x)",
        "1+sin(1/x)",
        "2+sin(log(x))",
        "1+x*sin(1/x)",
        "1+x",
        "x**2",
    ],
)
@pytest.mark.parametrize("order", [0, 3])
@pytest.mark.parametrize("direction", [1, -1])
@pytest.mark.parametrize("explicit_log", [False, True])
def test_log_series_coefficient_operators(argument, order, direction, explicit_log):
    assert run(sympy_bela, argument, order, direction, explicit_log) == run(
        sympy, argument, order, direction, explicit_log
    )
