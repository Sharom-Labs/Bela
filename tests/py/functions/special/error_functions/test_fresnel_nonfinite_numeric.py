"""Nonfinite Fresnel evaluation follows mpmath's magnitude arithmetic."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("function", ["fresnels", "fresnelc"])
@pytest.mark.parametrize(
    "argument", ["nan", "oo", "-oo", "zoo", "I*oo", "0", "Rational(1,3)"]
)
@pytest.mark.parametrize(
    "operation",
    [
        "{e}.evalf()",
        "cos({e})",
        "Eq(0,{e})",
        "({e}).is_extended_real",
        "0*({e})",
        "Min(0,{e})",
        "Max(0,{e})",
    ],
)
def test_numeric_dispatch(function, argument, operation):
    def run(module):
        ns = {
            name: getattr(module, name)
            for name in dir(module)
            if not name.startswith("_")
        }
        source = operation.format(e=f"{function}({argument})")
        try:
            value = eval(source, ns)
            return module.srepr(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            return (type(error).__name__, str(error))

    assert run(sympy_bela) == run(sympy)
