"""Binomial-series coefficient arithmetic uses Python operator dispatch."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from bounds_operator_compositions import expected_composition
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "series(x/assoc_legendre(2**x,1,atanh(zoo)),x,1,4)",
        "series(1/assoc_legendre(2**x,1,atanh(zoo)),x,1,3)",
        "series(1/(I*AccumBounds(-1,1)+x),x,0,4)",
        "collect(Add(AccumBounds(-oo,oo),Mul(x,AccumBounds(-oo,oo))),x)",
        "series((I*AccumBounds(-1,1)+x)**2,x,0,4)",
        "series(1/(I*AccumBounds(-2,3)+x+x**2),x,0,3)",
    ],
)
def test_pow_interval_coefficient_operators(source, sympy_reference):
    def outcome(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = sympy_reference.expected_value(
        (
            "test_pow_interval_coefficient_operators",
            source,
        ),
        lambda: outcome(sympy),
    )
    spec = {"kind": "pow_coeff", "source": source}
    assert outcome(sympy_bela) == expected_composition(spec, expected)
