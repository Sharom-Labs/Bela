"""Pow's real-part proof precedes the bound check, even for unknown bounds."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("exponent", [2, 7, 2**32 + 1, 2**64 + 1])
@pytest.mark.parametrize("base_kind", ["general", "real", "positive"])
@pytest.mark.parametrize("power_kind", ["real", "positive", "general"])
@pytest.mark.parametrize("operation", ["cancel", "expand"])
def test_power_real_part_branch_order(
    exponent, base_kind, power_kind, operation, sympy_reference
):
    def run(module):
        base_options = {} if base_kind == "general" else {base_kind: True}
        power_options = {} if power_kind == "general" else {power_kind: True}
        x = module.Symbol("x", **base_options)
        r = module.Symbol("r", **power_options)
        k = module.Symbol("k", integer=True)
        try:
            value = module.sqrt(((-x) ** (module.Integer(exponent) + k)) ** r)
            return "ok", module.srepr(getattr(module, operation)(value))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_power_real_part_branch_order",
            exponent,
            base_kind,
            power_kind,
            operation,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (exponent, base_kind, power_kind, operation)


@pytest.mark.parametrize(
    "source",
    [
        "(erfinv(I**(1/pi))**pi)**(1/pi)",
        "(erfcinv(I**(1/pi))**pi)**(1/pi)",
        "sqrt(erfinv(I**(1/pi))**pi)",
        "sqrt(erfcinv(I**(1/pi))**pi)",
        "solve(-erf(x**(S(1)/3))**pi+I,x)",
    ],
)
def test_power_real_part_proof_has_no_relational_fallback(source, sympy_reference):
    from module_namespace import public

    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_power_real_part_proof_has_no_relational_fallback",
            source,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, source
