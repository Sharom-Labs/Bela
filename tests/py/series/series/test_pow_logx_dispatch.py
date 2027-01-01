"""Power series only use the polygamma/EulerGamma fallback with logx."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "constant",
    [
        "digamma(Float('0.1',15))",
        "digamma(Float('0.1',30))",
        "digamma(Float('0.1',60))",
        "polygamma(1,Float('0.1',30))",
        "EulerGamma",
        "EulerGamma+digamma(a)",
    ],
)
@pytest.mark.parametrize("power", [-2, -1, 2])
@pytest.mark.parametrize("order", [1, 3, 5])
@pytest.mark.parametrize("explicit_logx", [False, True])
def test_pow_logx_dispatch(constant, power, order, explicit_logx, sympy_reference):
    def run(module):
        env = public(module)
        x = module.Symbol("x")
        env["a"] = module.Symbol("a", positive=True)
        try:
            c = eval(constant, env)
            value = (-module.cos(x) - c) ** power
            opts = {"logx": module.Symbol("L")} if explicit_logx else {}
            result = value.nseries(x, 0, order, **opts)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    expected = sympy_reference.expected_value(
        (
            "test_pow_logx_dispatch",
            constant,
            power,
            order,
            explicit_logx,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected


def test_a_symbolic_power_uses_the_given_logarithm():
    x, y, logx = sympy_bela.symbols("x y logx")
    series = (sympy_bela.sin(x) ** y).nseries(x, n=1, logx=logx)
    assert series == sympy_bela.exp(y * logx) + sympy_bela.O(
        x * sympy_bela.exp(y * logx), x
    )
