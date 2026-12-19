"""Generic Taylor terms use the same nth-derivative normalization as SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("name", ["catalan", "gamma", "loggamma", "erf"])
@pytest.mark.parametrize("order", [3, 4, 5])
def test_generic_taylor_derivative(name, order, sympy_reference):
    def outcome(module):
        x = module.Symbol("x")
        try:
            return "ok", module.srepr(
                module.series(getattr(module, name)(x), x, 0, order)
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    expected = sympy_reference.expected_value(
        (
            "test_generic_taylor_derivative",
            name,
            order,
        ),
        lambda: outcome(sympy),
    )
    assert outcome(sympy_bela) == expected
