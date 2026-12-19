"""Posify uses cached Basic.subs, including reflected powers and lazy errors."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "posify((x*y)**AccumBounds(-oo,oo))",
        "posify((x*y)**AccumBounds(1,2))",
        "powdenest((x*y)**AccumBounds(-oo,oo),force=True)",
        "series((x*y)**tan(oo),x,1,3)",
        "posify(sqrt(x**2))",
        "posify(log(x**2))",
    ],
)
def test_posify_substitution_dispatch(source):
    def outcome(module):
        ns = public(module)
        ns.update(zip("xy", module.symbols("x y")))
        try:
            value = eval(source, ns)
            if isinstance(value, tuple):
                expr, back = value
                value = expr.xreplace(back)
            return "ok", module.srepr(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    assert outcome(sympy_bela) == outcome(sympy)


def test_reflected_interval_power_lazy_exception_payload():
    def outcome(module):
        x = module.Symbol("x", positive=True)
        try:
            return "ok", module.srepr(module.AccumBounds(1, 2).__rpow__(x))
        except Exception as error:  # noqa: BLE001 - compare the error
            message = error.args[0]
            return (
                type(error).__name__,
                type(message).__name__,
                str(error),
                hasattr(message, "startswith"),
            )

    assert outcome(sympy_bela) == outcome(sympy)
