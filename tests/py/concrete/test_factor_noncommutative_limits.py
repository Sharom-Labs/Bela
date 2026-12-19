"""AddWithLimits._eval_factor extracts only commutative constants."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


def namespace(module, commutative):
    ns = public(module)
    ns.update(
        x=module.Symbol("x"),
        y=module.Symbol("y"),
        B=module.Symbol("B", commutative=commutative),
        C=module.Symbol("C", commutative=commutative),
    )
    return ns


@pytest.mark.parametrize("commutative", [False, True])
@pytest.mark.parametrize(
    "expression",
    [
        "x*B",
        "x/B",
        "y*x*B",
        "x*B*C",
        "ff(0,x)*B",
    ],
)
@pytest.mark.parametrize(
    "limits",
    [
        "Integral(e,x)",
        "Integral(e,(x,1,3),(y,1,2))",
        "Sum(e,(x,1,3))",
        "Sum(e,(x,1,3),(y,1,2))",
    ],
)
def test_factor_limits_noncommutative_constants(
    commutative, expression, limits, sympy_reference
):
    def run(module):
        ns = namespace(module, commutative)
        ns["e"] = eval(expression, ns)
        e = eval(limits, ns)
        return module.srepr(module.factor(e))

    expected = sympy_reference.expected_value(
        (
            "test_factor_limits_noncommutative_constants",
            commutative,
            expression,
            limits,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected


@pytest.mark.parametrize("commutative", [False, True])
@pytest.mark.parametrize(
    "expression",
    [
        "ff(0,x)*B",
        "ff(0,x)/B",
        "y*ff(0,x)*B",
        "sin(x)*B",
        "1/B+Abs(x)",
        "(Rational(2,3)*x+1/x)**B",
        "B*uppergamma(x,0)",
    ],
)
def test_integrate_noncommutative_factor_fallback(
    commutative, expression, sympy_reference
):
    def run(module):
        ns = namespace(module, commutative)
        return module.srepr(module.integrate(eval(expression, ns), ns["x"]))

    expected = sympy_reference.expected_value(
        (
            "test_integrate_noncommutative_factor_fallback",
            commutative,
            expression,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected
