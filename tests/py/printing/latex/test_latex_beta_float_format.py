"""Beta's f-string arguments use Float.__format__ rather than str or latex."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        'Float("1e-20")',
        'Float("1e-5")',
        'Float("1e-6")',
        'Float("1e-7")',
        'Float("1e20")',
        'Float("-2.5")',
        'Float("0.0")',
        "Rational(1,3)",
        "x+1",
        "I",
    ],
)
@pytest.mark.parametrize("swap", [False, True])
@pytest.mark.parametrize("exponent", [1, 2])
def test_latex_beta_float_format(source, swap, exponent):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        value = eval(source, ns)
        args = (value, ns["x"]) if swap else (ns["x"], value)
        return module.latex(module.beta(*args) ** exponent)

    assert run(sympy_bela) == run(sympy), (source, swap, exponent)
