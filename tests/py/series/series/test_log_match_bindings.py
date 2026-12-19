"""Log's monomial-match dictionary requires both coefficient and exponent."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

ARGUMENTS = [
    "im(x)",
    "im(2*x)",
    "im(x)**2",
    "im(x)+im(2*x)",
    "re(I*x)",
    "re(I*x)*cos(x)",
    "Abs(im(x))",
    "sin(x)",
    "x",
    "x**2",
    "2*x**3",
    "1+x",
    "2",
    "re(x)",
    "Abs(x)",
    "im(I*x)",
    "sign(x)",
]


def outcome(module, argument, order, direction, explicit_log):
    env = public(module)
    x = env["x"] = module.Symbol("x")
    value = module.log(eval(argument, env))
    try:
        result = value.nseries(
            x,
            0,
            order,
            logx=module.Symbol("L") if explicit_log else None,
            cdir=direction,
        )
        return "ok", module.srepr(result)
    except Exception as error:  # noqa: BLE001 - compare the error
        return (
            "err",
            type(error).__name__,
            str(error),
            tuple(
                module.srepr(arg) if hasattr(arg, "args") else repr(arg)
                for arg in error.args
            ),
        )


@pytest.mark.parametrize("argument", ARGUMENTS)
@pytest.mark.parametrize("order", [0, 1, 3])
@pytest.mark.parametrize("direction", [1, -1])
@pytest.mark.parametrize("explicit_log", [False, True])
def test_log_requires_bound_monomial_exponent(argument, order, direction, explicit_log):
    assert outcome(sympy_bela, argument, order, direction, explicit_log) == outcome(
        sympy, argument, order, direction, explicit_log
    )
