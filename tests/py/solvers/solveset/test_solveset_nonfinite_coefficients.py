"""Explicit EX conversion in _solve_as_poly, not inferred-domain roots."""

import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from support.adoptions.nonfinite_solver_capabilities import nonfinite_solver_expected
from verified_sympy_bugs import corrected


@pytest.mark.parametrize(
    "coefficient",
    ["oo", "-oo", "zoo", "nan", "I*oo", "Integer(2)", 'Float("1.25",30)', "y"],
)
@pytest.mark.parametrize("source", ["x**2+a", "x*(x+a)", "(x+a)/(x+2)", "x+a+1/x"])
@pytest.mark.parametrize(
    "operation", ["solveset(f,x)", "solveset(f,x,S.Reals)", 'Poly(f,x,domain="EX")']
)
def test_solver_nonfinite_coefficients(coefficient, source, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), y=module.Symbol("y"))
        try:
            ns["a"] = eval(coefficient, ns)
            ns["f"] = eval(source, ns)
            result = eval(operation, ns)
            return "ok", re.sub(
                r"dummy_index=-?\d+", "dummy_index=N", module.srepr(result)
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_solver_nonfinite_coefficients",
            coefficient,
            source,
            operation,
        ),
        lambda: run(sympy),
    )
    expected = nonfinite_solver_expected(
        ("solveset", coefficient, source, operation), expected
    )
    expected = corrected(
        ("solveset.nonfinite-product", coefficient, source, operation), expected
    )
    assert run(sympy_bela) == expected, (coefficient, source, operation)


@pytest.mark.parametrize(
    "source",
    [
        "acoth(x*x)",
        "exp_polar(x*x)",
        "cos(x)*(1+x*(x+zoo))",
        "x+(x-1)*x**Rational(3,2)*(x*oo)",
        "zoo/x+x*y",
        "(zoo**2*x**2+x)/(cos(p)-x)",
    ],
)
def test_original_nonfinite_solvesets(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            p=module.Symbol("p", positive=True),
        )
        try:
            result = module.solveset(eval(source, ns), ns["x"])
            return "ok", re.sub(
                r"dummy_index=-?\d+", "dummy_index=N", module.srepr(result)
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_original_nonfinite_solvesets",
            source,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, source


@pytest.mark.parametrize(
    "coefficient", ["oo", "-oo", "zoo", "nan", "Integer(2)", 'Float("1.25",30)']
)
@pytest.mark.parametrize(
    "operation",
    [
        "Poly(x+a,x,domain=EXRAW)",
        "EX.to_sympy(EX.from_sympy(a))",
        "EXRAW.to_sympy(EXRAW.from_sympy(a))",
    ],
)
def test_raw_and_from_sympy_remain_unrestricted(
    coefficient, operation, sympy_reference
):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            ns["a"] = eval(coefficient, ns)
            return "ok", module.srepr(eval(operation, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_raw_and_from_sympy_remain_unrestricted",
            coefficient,
            operation,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (coefficient, operation)
