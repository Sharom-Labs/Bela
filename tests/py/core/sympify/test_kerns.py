"""``kernS`` preserves grouping, container types, argument ownership and
errors, and keeps its two-argument Mul, as SymPy's."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from reference_outcome import expected_outcome


def function(lib):
    return importlib.import_module(f"{lib.__name__}.core.sympify").kernS


def canonical(value):
    if isinstance(value, list):
        return "list", [canonical(x) for x in value]
    if isinstance(value, tuple):
        return "tuple", tuple(canonical(x) for x in value)
    if isinstance(value, set):
        return "set", sorted(canonical(x) for x in value)
    if isinstance(value, str):
        return "str", value
    return "expr", str(value)


def test_table_identity_and_signature():
    obj = function(sympy_bela)
    assert inspect.signature(obj) == inspect.signature(function(sympy))


@pytest.mark.parametrize(
    "source",
    [
        "2*(x+y)",
        "-(x+1)",
        "2*(x+3*(y+z))",
        "(x+y)**(2*(z+1))",
        "2**(x+y)",
        "_a+2*(x+y)",
        "2*\x1c(x+y)",
        "[2*(x+y),3*(x+y)]",
        "(2*(x+y),3*(x+y))",
        "{2*(x+y),3*(x+y)}",
        "'2*(x+y)'",
        "sin(2*(x+y))",
    ],
)
def test_grouping_and_container_types(source):
    expected = function(sympy)(source)
    actual = function(sympy_bela)(source)
    assert canonical(actual) == canonical(expected)


@pytest.mark.parametrize("source", ["-(x-(y+z))", "2*(x+y", "x+y)"])
def test_parse_errors(source):
    def run(lib):
        error = importlib.import_module(f"{lib.__name__}.core.sympify").SympifyError
        with pytest.raises(error) as caught:
            function(lib)(source)
        return str(caught.value)

    assert run(sympy_bela) == run(sympy)


def test_list_input_not_mutated():
    values = ["x+y", "2*(x+y)"]
    before = values[:]
    assert canonical(function(sympy_bela)(values)) == canonical(function(sympy)(values))
    assert values == before


def test_kernS_keeps_the_two_argument_mul(sympy_reference):
    def run(M):
        from importlib import import_module

        kernS = import_module(M.__name__ + ".core.sympify").kernS
        return M.srepr(kernS("-(x + 1)*3").args)

    expected = expected_outcome(
        sympy_reference, "kernS('-(x + 1)*3').args", lambda: run(sympy)
    )
    assert run(sympy_bela) == expected
