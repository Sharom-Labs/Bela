"""Leading-term retries preserve powsimp's self-negating-base semantics."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "assumptions", [{}, {"rational": True}, {"real": True}, {"positive": True}]
)
@pytest.mark.parametrize("power", [-1, 2, 3])
@pytest.mark.parametrize("order", [3, 5])
def test_atan2_power_series_after_leading_cancellation(
    assumptions, power, order, sympy_reference
):
    def outcome(module):
        x = module.Symbol("x")
        q = module.Symbol("q", **assumptions)
        try:
            result = (module.atan2(q, x) ** power).nseries(x, 0, order)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    expected = sympy_reference.expected_value(
        (
            "test_atan2_power_series_after_leading_cancellation",
            assumptions,
            power,
            order,
        ),
        lambda: outcome(sympy),
    )
    assert outcome(sympy_bela) == expected


def test_cancelled_atan_leading_coefficient(sympy_reference):
    def outcome(module):
        x = module.Symbol("x")
        q = module.Symbol("q", rational=True)
        result = (module.atan(q / x) - module.atan(module.zoo * q)).leadterm(x)
        return tuple(module.srepr(v) for v in result)

    expected = sympy_reference.expected_value(
        ("test_cancelled_atan_leading_coefficient",), lambda: outcome(sympy)
    )
    assert outcome(sympy_bela) == expected
