"""Infinity cases of factorial products do not narrow the order to i64."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("function", ["rf", "ff"])
@pytest.mark.parametrize("base", ["oo", "-oo", "zoo", "nan"])
@pytest.mark.parametrize(
    "order",
    [
        "0",
        "1",
        "2",
        "-1",
        "-2",
        "2**64+1",
        "2**64+2",
        "-2**64-1",
        "-2**64-2",
        "2**128+1",
        "-2**128-1",
    ],
)
def test_factorial_infinite_large_order(function, base, order):
    # zoo has no infinity shortcut in the oracle: avoid huge finite products.
    if base == "zoo" and "**" in order:
        pytest.skip("oracle iterates a huge product for complex infinity")

    def run(module):
        env = public(module)
        try:
            return "ok", module.srepr(eval(f"{function}({base},{order})", env))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), (function, base, order)
