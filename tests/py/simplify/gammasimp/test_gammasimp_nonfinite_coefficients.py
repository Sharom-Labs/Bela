"""Gamma multiplication runs retain Number coefficients, including infinity."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

SOURCES = [
    "gamma(x-oo)/gamma(-oo)",
    "gamma(x+oo)/gamma(x-oo)",
    "gamma(x+oo)*gamma(x)",
    "gamma(x-oo)*gamma(x)",
    "gamma(x+oo)*gamma(x+oo+1)",
    "gamma(x+zoo)*gamma(x)",
    "gamma(x+I*oo)*gamma(x)",
    "gamma(x+nan)*gamma(x)",
    "ff(x,oo)",
    "ff(x,-oo)",
    "binomial(x,-oo)",
    "binomial(x,oo)",
    "gamma(x)*gamma(x+Rational(1,2))",
    "gamma(x)*gamma(x+Rational(1,3))*gamma(x+Rational(2,3))",
    'gamma(x+Float("0.5"))*gamma(x+1)',
    'gamma(x+Float("1.5"))*gamma(x+Rational(1,2))',
    "gamma(x+Rational(1,3))*gamma(x+Rational(5,3))*gamma(x+1)",
    "simplify_logic(Lt(0,ff(x,oo)))",
    "simplify_logic(Le(binomial(x,-oo),x))",
]


# SymPy takes the coefficient, infinite or a Float, for a fraction. Nothing can be
# combined in these products.
UNCHANGED = {
    "gamma(x+oo)*gamma(x)",
    "gamma(x-oo)*gamma(x)",
    'gamma(x+Float("0.5"))*gamma(x+1)',
}


@pytest.mark.parametrize("source", SOURCES)
@pytest.mark.parametrize("operation", ["gammasimp", "combsimp", "simplify"])
def test_gammasimp_number_coefficients(source, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return "ok", module.srepr(getattr(module, operation)(eval(source, ns)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_gammasimp_number_coefficients",
            source,
            operation,
        ),
        lambda: run(sympy),
    )
    if source in UNCHANGED:
        assert expected == ("err", "AttributeError")
        ns = public(sympy_bela) | {"x": sympy_bela.Symbol("x")}
        expected = "ok", sympy_bela.srepr(eval(source, ns))
    assert run(sympy_bela) == expected, (source, operation)
