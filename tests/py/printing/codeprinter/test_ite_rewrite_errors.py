"""Pretty must not turn an ITE rewrite failure into a fallback string."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("value", ["-oo", "oo", "zoo", "I", "I*oo", "nan", "1", "-1"])
@pytest.mark.parametrize("unicode", [False, True])
def test_ite_rewrite_errors(value, unicode):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            result = module.pretty(
                eval(f"ITE(Le(0,Piecewise((-1,x),({value},True))),x,0)", ns),
                use_unicode=unicode,
            )
            return "ok", result
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (value, unicode)
