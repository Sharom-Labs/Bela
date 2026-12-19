"""Shared immutable fixture bindings must not cache evaluated test inputs."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from code_exprs import namespace


@pytest.mark.parametrize("module", [sympy, sympy_bela])
def test_printer_namespace_mapping_is_fresh(module):
    first = namespace(module)
    first.pop("sin")
    first["x"] = 17
    first["test_local"] = 42
    eval("1", first)  # eval mutates its globals mapping
    second = namespace(module)
    assert second["sin"] is module.sin
    assert second["x"] == module.Symbol("x")
    assert "test_local" not in second
    assert "__builtins__" not in second
    assert second is not first


@pytest.mark.parametrize("module", [sympy, sympy_bela])
def test_printer_expressions_and_mutable_inputs_are_rebuilt(module):
    first = eval("Matrix([[x, 1]])", namespace(module))
    second = eval("Matrix([[x, 1]])", namespace(module))
    assert first == second
    assert first is not second
    first[0, 0] = 2
    assert second[0, 0] == module.Symbol("x")
