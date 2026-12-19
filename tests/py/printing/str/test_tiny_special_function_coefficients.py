"""Tiny numeric factors must not turn printing into a precision overflow."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("n", [1000, 2**64 + 1, 10**30])
@pytest.mark.parametrize(
    "factor",
    [
        "fresnelc(csch(n))",  # Campaign 4, seed 401, case 675731.
        "fresnels(csch(n))",
        "hyper([1],[2,3],exp(-n))",
        "hyper([1,2],[3,4,5],exp(-n))",
    ],
)
@pytest.mark.parametrize(
    "operation", ["str(f)", "srepr(f)", "latex(f)", "f.as_ordered_terms()"]
)
def test_tiny_special_function_coefficients(n, factor, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            n=module.Integer(n),
            x=module.Symbol("x"),
            c=module.Symbol("c", complex=True, finite=True),
        )
        ns["f"] = eval(
            f"(c+Rational(4,3)+EulerGamma/x)*({factor})+Float('1.0',60)+pi", ns
        )
        return repr(eval(operation, ns))

    expected = sympy_reference.expected_value(
        ("tiny_special_function_coefficients", n, factor, operation),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected


@pytest.mark.parametrize("n", [1000, 2**64 + 1, 10**30])
@pytest.mark.parametrize(
    "source",
    [
        "fresnelc(csch(n))",
        "fresnels(csch(n))",
        "hyper([1],[2,3],exp(-n))",
        "hyper([1,2],[3,4,5],exp(-n))",
    ],
)
@pytest.mark.parametrize("digits", [15, 30])
def test_tiny_special_function_evalf(n, source, digits, sympy_reference):
    def run(module):
        ns = public(module)
        ns["n"] = module.Integer(n)
        return module.srepr(eval(source, ns).evalf(digits))

    expected = sympy_reference.expected_value(
        ("tiny_special_function_evalf", n, source, digits), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected
