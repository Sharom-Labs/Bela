"""collect.parse_term distinguishes Number from complex/nonfinite expressions."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "exponent",
    [
        "oo",
        "-oo",
        "zoo",
        "I*oo",
        "nan",
        "Rational(3,2)",
        'Float("1.5")',
        "I",
        "2*I",
    ],
)
@pytest.mark.parametrize("exact", [False, True, None])
@pytest.mark.parametrize("evaluate", [False, True])
def test_collect_number_class_exponents(exponent, exact, evaluate):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), k=module.Symbol("k", integer=True))
        try:
            e = eval("expand((x-k)*x**(" + exponent + "))", ns)
            result = module.collect(e, ns["x"], exact=exact, evaluate=evaluate)
            if isinstance(result, dict):
                return "ok", [
                    (module.srepr(k), module.srepr(v)) for k, v in result.items()
                ]
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (exponent, exact, evaluate)
