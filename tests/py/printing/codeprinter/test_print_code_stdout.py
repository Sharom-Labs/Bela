"""print_<lang>_code writes the same stdout as SymPy and returns None."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

OUTPUTS = [
    ("codeprinter", "print_rust_code", "rust_code"),
    ("glsl", "print_glsl", "glsl_code"),
    ("jscode", "print_jscode", "jscode"),
    ("julia", "print_julia_code", "julia_code"),
    ("maple", "print_maple_code", "maple_code"),
    ("octave", "print_octave_code", "octave_code"),
    ("rcode", "print_rcode", "rcode"),
]


@pytest.mark.parametrize("module,name,formatter", OUTPUTS)
def test_print_code_stdout_matches_sympy(module, name, formatter, capfd):
    reference = getattr(importlib.import_module(f"sympy.printing.{module}"), name)
    operation = getattr(importlib.import_module(f"sympy_bela.printing.{module}"), name)
    assert reference(sympy.Symbol("x") ** 2 + 1, assign_to="answer") is None
    expected = capfd.readouterr().out
    expr = sympy_bela.Symbol("x") ** 2 + 1
    assert operation(expr, assign_to="answer") is None
    assert capfd.readouterr().out == expected
