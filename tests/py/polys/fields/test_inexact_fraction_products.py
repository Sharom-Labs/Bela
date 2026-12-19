"""Cross-cancel only in exact domains: RR products must round first."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("precision", [20, 53, 103, None])
@pytest.mark.parametrize("operation", ["a*b", "a/b", "b/a", "a*a", "a/a", "b*b"])
def test_inexact_fraction_products(precision, operation):
    def run(module):
        ground = module.QQ if precision is None else module.RealField(precision)
        _, u = module.field("u", ground)
        a = (u + ground("0.1")) / (u + ground("0.2"))
        b = (u + ground("0.2")) / (u + ground("3.14159"))
        try:
            value = eval(operation, {"a": a, "b": b})
            return "ok", module.srepr(value.as_expr())
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (precision, operation)


@pytest.mark.parametrize("base", ["0.1", "2.0"])
def test_inexact_fraction_identity_still_converts_coefficients(base):
    def run(module):
        ground = module.RealField(20)
        _, u = module.field("u", ground)
        huge = ground(module.Float(base) ** module.Integer(2**64 + 1))
        a = u + huge
        try:
            return "ok", module.srepr((a / a).as_expr())
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), base
