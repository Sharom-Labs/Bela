"""Gamma's intlike check follows master's terminating real-round dispatch."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from support.adoptions.solver_kernel_adoptions import solver_kernel_expected


@pytest.mark.parametrize(
    "source",
    [
        "polylog(2,1/gamma(tan(1)))",
        "simplify(1/gamma(tan(1))-1)",
        "(1/gamma(tan(1))-1).rewrite(exp)",
        "gamma(tan(1)).is_real",
        "polylog(2,1/gamma(sin(1)))",
        "polylog(2,1/gamma(cos(1)))",
        "polylog(2,1/gamma(sqrt(2)))",
        "polylog(2,1/gamma(I))",
        "polylog(2,1/gamma(-I))",
        'polylog(2,1/gamma(Float("1.5")))',
        "int(tan(1))",
        "int(sin(1))",
        "int(sqrt(2))",
    ],
)
def test_gamma_round_real_component(source, sympy_reference):
    def run(module):
        try:
            return "ok", module.srepr(eval(source, public(module)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_gamma_round_real_component",
            source,
        ),
        lambda: run(sympy),
    )
    expected = solver_kernel_expected(("gamma_round", source), expected)
    assert run(sympy_bela) == expected, source
