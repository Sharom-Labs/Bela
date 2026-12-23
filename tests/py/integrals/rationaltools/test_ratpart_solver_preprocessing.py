"""ratint_ratpart uses solve, including Float preprocessing/restoration."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good
from module_namespace import public
from regular_rational_adoptions import regular_rational_expected


@pytest.mark.parametrize("precision", [5, 15, 30, 60])
@pytest.mark.parametrize("coefficient", ["0.1", "1e-20", "2e10"])
@pytest.mark.parametrize(
    "expression",
    [
        "z+c/x",
        "(k+x-c)/x",
        "c-x**-2",
        "log(x+c)",
    ],
)
def test_integrate_ratpart_solver_preprocessing(
    precision, coefficient, expression, sympy_reference
):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            z=module.Symbol("z"),
            k=module.Symbol("k", integer=True),
            c=module.Float(coefficient, precision),
        )
        return module.srepr(module.integrate(eval(expression, ns), ns["x"]))

    expected = sympy_reference.expected_value(
        (
            "test_integrate_ratpart_solver_preprocessing",
            precision,
            coefficient,
            expression,
        ),
        lambda: run(sympy),
    )
    expected = regular_rational_expected(
        ("integrate", precision, coefficient, expression), expected
    )
    ns = {
        **public(sympy_bela),
        "x": sympy_bela.Symbol("x"),
        "z": sympy_bela.Symbol("z"),
        "k": sympy_bela.Symbol("k", integer=True),
        "c": sympy_bela.Float(coefficient, precision),
    }
    assert_same_or_as_good(eval(expression, ns), ns["x"], run(sympy_bela), expected)


@pytest.mark.parametrize("precision", [5, 15, 30, 60])
@pytest.mark.parametrize("coefficient", ["0.1", "1e-20", "2e10"])
@pytest.mark.parametrize("operation", ["ratint", "ratint_ratpart"])
def test_ratpart_direct_solver_preprocessing(
    precision, coefficient, operation, sympy_reference
):
    def run(module):
        x = module.Symbol("x")
        c = module.Float(coefficient, precision)
        tools = import_module(module.__name__ + ".integrals.rationaltools")
        if operation == "ratint":
            return module.srepr(tools.ratint(c - x**-2, x))
        rat, log = tools.ratint_ratpart(module.Poly(c, x), module.Poly(x**2, x), x)
        return module.srepr(rat), module.srepr(log)

    expected = sympy_reference.expected_value(
        (
            "test_ratpart_direct_solver_preprocessing",
            precision,
            coefficient,
            operation,
        ),
        lambda: run(sympy),
    )
    expected = regular_rational_expected(
        ("direct", precision, coefficient, operation), expected
    )
    assert run(sympy_bela) == expected


@pytest.mark.parametrize(
    "expression",
    [
        '1/x+sin(Float("1.0")+I+y)',
        '(1+x)*lowergamma(Float("-2.5"),1)/x',
        'besseli(2,1)/x-Float("3.14159")',
        "(1/x+x)*arg(k)",
        '(1/(x-Float("2e10",5)))**2',
    ],
)
def test_ratpart_solver_evaluates_nonpolynomial_coefficients(
    expression, sympy_reference
):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            k=module.Symbol("k", integer=True),
        )
        return module.srepr(module.integrate(eval(expression, ns), ns["x"]))

    expected = sympy_reference.expected_value(
        (
            "test_ratpart_solver_evaluates_nonpolynomial_coefficients",
            expression,
        ),
        lambda: run(sympy),
    )
    if expression == "(1/x+x)*arg(k)":
        # PR #28189: 1.14 loses the entire logarithmic residue. Reviewed
        # against isolated pinned-master complete-root separation; preserve
        # the old cache and fail closed if its recorded outcome changes.
        x, k = sympy.Symbol("x"), sympy.Symbol("k", integer=True)
        polynomial_part = x**2 * sympy.arg(k) / 2
        assert expected == sympy.srepr(polynomial_part)
        residue = sympy.Piecewise(
            (sympy.pi, k < 0), (0, sympy.Ne(k, 0)), (sympy.nan, True)
        )
        expected = sympy.srepr(polynomial_part + residue * sympy.log(x))
    if expression == '(1/(x-Float("2e10",5)))**2':
        # The double root 2e10 is exact here; SymPy's rounded discriminant
        # makes an arctangent of it.
        assert "atan" in expected
        x = sympy_bela.Symbol("x")
        root = sympy_bela.Float("2e10", 5)
        expected = sympy_bela.srepr(-1 / (x - root))
    assert run(sympy_bela) == expected
