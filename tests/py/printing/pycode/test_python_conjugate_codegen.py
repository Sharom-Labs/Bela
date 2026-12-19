"""The standard scalar conjugation protocol must produce executable code."""

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.printing.lambdarepr import LambdaPrinter, NumExprPrinter
from sympy_bela.sympy.printing.numpy import NumPyPrinter, SciPyPrinter
from sympy_bela.sympy.printing.pycode import (
    CmathPrinter,
    MpmathPrinter,
    PythonCodePrinter,
    SymPyPrinter,
)

PRINTERS = [
    PythonCodePrinter,
    LambdaPrinter,
    MpmathPrinter,
    CmathPrinter,
    SymPyPrinter,
]
# Pinned master's `NumPyPrinter._print_conjugate`: the array function, as the
# 1.14 `lambdify` namespace's `conjugate` (NumPy scalars stay NumPy scalars).
NUMPY_PRINTERS = [NumPyPrinter, SciPyPrinter]


@pytest.mark.parametrize("printer", PRINTERS)
@pytest.mark.parametrize("value", [0, -3, 2.5, 3 + 4j, -2 - 5j])
def test_generated_scalar_conjugate_executes(printer, value):
    x = sympy_bela.Symbol("x")
    source = printer().doprint(sympy_bela.conjugate(x))
    assert source == "(x).conjugate()"
    assert (
        eval(compile(source, "conjugate-certificate", "eval"), {"x": value})
        == value.conjugate()
    )


@pytest.mark.parametrize("printer", NUMPY_PRINTERS)
@pytest.mark.parametrize("value", [0, -3, 2.5, 3 + 4j, -2 - 5j])
def test_numpy_conjugate_is_the_array_function(printer, value):
    import numpy

    x = sympy_bela.Symbol("x")
    source = printer().doprint(sympy_bela.conjugate(x))
    assert source == "numpy.conjugate(x)"
    namespace = {"x": value, "numpy": numpy}
    result = eval(compile(source, "conjugate-np", "eval"), namespace)
    assert result == numpy.conjugate(value)
    assert type(result) is type(numpy.conjugate(value))
    expression = sympy_bela.conjugate(x + 2, evaluate=False)
    assert printer().doprint(expression, assign_to="r") == "r = numpy.conjugate(x + 2)"


@pytest.mark.parametrize("printer", PRINTERS)
def test_parentheses_preserve_composite_argument_and_assignment(printer):
    x = sympy_bela.Symbol("x")
    expression = sympy_bela.conjugate(x + 2, evaluate=False)
    source = printer().doprint(expression, assign_to="result")
    assert source == "result = (x + 2).conjugate()"
    namespace = {"x": 3 + 4j}
    exec(compile(source, "conjugate-assignment", "exec"), namespace)  # noqa: S102
    assert namespace["result"] == 5 - 4j


def test_leaf_override_and_numexpr_specialization():
    class Upper(PythonCodePrinter):
        def _print_Symbol(self, expr):
            return str(expr).upper()

    x = sympy_bela.Symbol("x")
    assert Upper().doprint(sympy_bela.conjugate(x)) == "(X).conjugate()"
    assert (
        NumExprPrinter().doprint(sympy_bela.conjugate(x))
        == "numexpr.evaluate('conj(x)', truediv=True)"
    )


def test_complex_array_protocol():
    import numpy as np

    x = sympy_bela.Symbol("x")
    values = np.array([3 + 4j, -2 - 5j, 0j])
    source = NumPyPrinter().doprint(sympy_bela.conjugate(x))
    namespace = {"x": values, "numpy": np}
    actual = eval(compile(source, "conjugate-array", "eval"), namespace)
    np.testing.assert_array_equal(actual, np.array([3 - 4j, -2 + 5j, 0j]))
    np.testing.assert_array_equal(values, np.array([3 + 4j, -2 - 5j, 0j]))
