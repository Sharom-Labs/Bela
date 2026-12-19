"""exp_polar inherits Naturals0 nargs, not a singleton unary nargs set."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "exp_polar(x)",
        "exp_polar(x**2)",
        "exp_polar(x+x**2)",
        "exp_polar(1+x)",
        "exp_polar(x+xi)",
        "F(x)",
        "sinc(x)",
        "sin(x)",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "f.nseries(x,0,3)",
        "series(f,x,0,3)",
        "series(f,x,1,3)",
        'series(f,x,0,3,dir="-")',
    ],
)
def test_unrestricted_function_nargs(source, operation, sympy_reference):
    def run(module):
        # Subs equality ignores bound variable names. Clear prior canonical
        # representatives in both engines before comparing visible forms.
        module.core.cache.clear_cache()
        ns = public(module)
        ns.update(x=module.Symbol("x"), xi=module.Symbol("xi"), F=module.Function("F"))
        try:
            ns["f"] = eval(source, ns)
            return "ok", module.srepr(eval(operation, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_unrestricted_function_nargs",
            source,
            operation,
        ),
        lambda: run(sympy),
    )
    if source == "sinc(x)" and operation == "series(f,x,1,3)":
        assert expected == (
            "ok",
            "Mul(Pow(Symbol('x'), Integer(-1)), sin(Symbol('x')))",
        )
        # Taylor-expand the SAME entire function at 1, not an unexpanded
        # rewrite sin(x)/x. f'(1)=cos(1)-sin(1), f''(1)=sin(1)-2*cos(1).
        ns = public(sympy_bela)
        ns["x"] = sympy_bela.Symbol("x")
        value = eval(
            "sin(1)+(x-1)*(cos(1)-sin(1))+(x-1)**2*(sin(1)/2-cos(1))+O((x-1)**3,(x,1))",
            ns,
        )
        expected = ("ok", sympy_bela.srepr(value))
    assert run(sympy_bela) == expected, (source, operation)
