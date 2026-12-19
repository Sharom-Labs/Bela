"""Poly ground operations use Domain.convert, including non-coefficient atoms."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("domain", ["ZZ", "QQ", "EX", "ZZ[t]"])
@pytest.mark.parametrize(
    "value", ["oo", "-oo", "zoo", "nan", "Integer(2)", "Rational(2,3)"]
)
@pytest.mark.parametrize(
    "operation",
    ["mul_ground", "add_ground", "sub_ground", "quo_ground", "exquo_ground"],
)
def test_ground_domain_conversion(domain, value, operation):
    def run(module):
        ns = public(module)
        x = module.Symbol("x")
        try:
            p = module.Poly(x, x, domain=domain)
            result = getattr(p, operation)(eval(value, ns))
            return "ok", module.srepr(result.as_expr()), str(result.domain)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), (domain, value, operation)
