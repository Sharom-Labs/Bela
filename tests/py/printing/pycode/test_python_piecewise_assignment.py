"""Python Piecewise assignment must compile and execute (#28371)."""

import ast

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.codegen.ast import Assignment, CodeBlock
from sympy_bela.sympy.printing.lambdarepr import LambdaPrinter
from sympy_bela.sympy.printing.pycode import (
    CmathPrinter,
    MpmathPrinter,
    PythonCodePrinter,
    SymPyPrinter,
)

PRINTERS = [PythonCodePrinter, SymPyPrinter, MpmathPrinter, CmathPrinter, LambdaPrinter]


def test_literal_reference_bug_and_corrected_original_master_case():
    x, a, b, c = sympy_bela.symbols("x a b c")
    expression = sympy_bela.Piecewise((a + b, c), (0, True))
    for printer in [PythonCodePrinter, SymPyPrinter]:
        actual = printer().doprint(expression, assign_to=x)
        assert actual == "x = ((a + b) if c else (0))"


@pytest.mark.parametrize("printer", PRINTERS)
@pytest.mark.parametrize(
    "mode", ["assign_to", "assignment", "direct_method", "block", "multiple"]
)
@pytest.mark.parametrize("condition", [False, True])
def test_scalar_assignment_executes_both_branches(printer, mode, condition):
    x, y, a, b, c = sympy_bela.symbols("x y a b c")
    expression = sympy_bela.Piecewise((a + b, c), (0, True))
    instance = printer()
    if mode == "assign_to":
        source = instance.doprint(expression, assign_to=x)
    elif mode == "assignment":
        source = instance.doprint(Assignment(x, expression))
    elif mode == "direct_method":
        source = instance._print_Assignment(Assignment(x, expression))
    elif mode == "block":
        source = instance.doprint(
            CodeBlock(Assignment(x, expression), Assignment(y, x + 1))
        )
    else:
        source = instance.doprint([expression, expression], assign_to=[x, y])
    tree = ast.parse(source)
    assert all(isinstance(statement, ast.Assign) for statement in tree.body)
    assert len(tree.body) == (2 if mode in ["block", "multiple"] else 1)
    namespace = {
        "a": 7,
        "b": -3,
        "c": condition,
        "x": "not assigned",
        "y": "not assigned",
    }
    exec(compile(tree, "native-piecewise-assignment", "exec"), namespace)  # noqa: S102 - trusted native output
    expected = 4 if condition else 0
    assert namespace["x"] == expected
    if mode == "block":
        assert namespace["y"] == expected + 1
    elif mode == "multiple":
        assert namespace["y"] == expected


@pytest.mark.parametrize("printer", PRINTERS)
@pytest.mark.parametrize(
    "first, second, expected", [(True, True, 4), (False, True, -7), (False, False, 0)]
)
def test_nested_piecewise_branch_chain(printer, first, second, expected):
    x, a, b, c, d = sympy_bela.symbols("x a b c d")
    expression = sympy_bela.Piecewise((a + b, c), (-a, d), (0, True))
    source = printer().doprint(expression, assign_to=x)
    namespace = {"a": 7, "b": -3, "c": first, "d": second}
    exec(compile(source, "piecewise-chain", "exec"), namespace)  # noqa: S102 - trusted native output
    assert namespace["x"] == expected


def test_subclass_print_hooks_are_preserved():
    class Upper(PythonCodePrinter):
        def _print_Symbol(self, expression):
            return expression.name.upper()

    x, a, b, c = sympy_bela.symbols("x a b c")
    source = Upper().doprint(sympy_bela.Piecewise((a + b, c), (0, True)), assign_to=x)
    assert source == "X = ((A + B) if C else (0))"


@pytest.mark.parametrize("printer", PRINTERS)
@pytest.mark.parametrize("condition", [False, True])
def test_missing_default_retains_python_none_semantics(printer, condition):
    x, a, b, c = sympy_bela.symbols("x a b c")
    source = printer().doprint(sympy_bela.Piecewise((a + b, c)), assign_to=x)
    namespace = {"a": 7, "b": -3, "c": condition}
    exec(compile(source, "partial-piecewise", "exec"), namespace)  # noqa: S102 - trusted native output
    assert namespace["x"] == (4 if condition else None)
