"""log's coefficient query requires an Expr, not merely a sympified Basic."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "argument",
    [
        "true",
        "false",
        "Eq(0,0)",
        "Eq(x,1)",
        "Ne(x,1)",
        "Lt(x,1)",
        "And(x,y)",
        "Or(x,y)",
        "Not(x)",
        "FiniteSet(1,2)",
        "Interval(0,1)",
        "Tuple(1,2)",
        "x",
        "0",
        "1",
        "I",
        "oo",
        "zoo",
        "nan",
    ],
)
@pytest.mark.parametrize(
    "form",
    [
        "log({a})",
        "log({a},E)",
        "log({a},1)",
        "log({a},evaluate=False)",
    ],
)
def test_log_non_expr_coefficient_protocol(argument, form):
    source = form.format(a=argument)

    def run(module):
        env = public(module)
        env.update(zip("xy", module.symbols("x y")))
        try:
            value = eval(source, env)
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)
        return "ok", module.srepr(value)

    assert run(sympy_bela) == run(sympy), source
