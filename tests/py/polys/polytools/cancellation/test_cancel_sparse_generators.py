"""Cancellation must not densify products in many inferred generators."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("degree", [4, 8, 12, 13])
@pytest.mark.parametrize(
    "source",
    [
        "exp(rf(y+z,N))",
        "exp(-rf(y+z,N))",
        "exp(ff(y+z,N))",
        "(exp(rf(y+z,N))+1)/exp(rf(y+z,N))",
        "exp(rf(y+z,N))/(exp(rf(y+z,N))+1)",
    ],
)
def test_cancel_many_inferred_generators(source, degree, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(y=module.Symbol("y"), z=module.Symbol("z"), N=degree)
        result = module.cancel(eval(source, ns))
        return module.srepr(result)

    expected = sympy_reference.expected_value(
        (
            "test_cancel_many_inferred_generators",
            source,
            degree,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (source, degree)


@pytest.mark.parametrize(
    "source",
    [
        '(Float("1.0",30)*x+x**2)',
        '(Float("0.5",30)*x+Float("0.25",60)*x**2)/(x+1)',
        "(I*x**2+I*x)/(I*x)",
        "(sqrt(2)*x+sqrt(2))/(x+1)",
        "(Rational(1,2)*x**2+Rational(1,3)*x)/(x+1)",
        "(x**2-1)/(x-1)",
        "(exp(x)**2-1)/(exp(x)-1)",
        "(sin(x)**2-1)/(sin(x)-1)",
        "zoo*x+zoo",
        "oo*x+oo",
        "x+nan",
        "1/(x**2-1)",
        "Rational(1,3)",
        "sqrt(2)",
    ],
)
def test_cancel_sparse_domain_conversion(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"))
        try:
            result = module.cancel(eval(source, ns))
            return "ok", module.srepr(result), str(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = sympy_reference.expected_value(
        (
            "test_cancel_sparse_domain_conversion",
            source,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, source
