"""get_math_macros: symbolic keys and values as SymPy, a fresh dict per call."""

import importlib

import sympy
import sympy_bela.sympy as sympy_bela


def test_math_macros_match_sympy():
    reference = importlib.import_module("sympy.printing.c").get_math_macros()
    operation = importlib.import_module("sympy_bela.sympy.printing.c").get_math_macros
    expected = [(str(key), value) for key, value in reference.items()]
    actual = operation()
    assert [(str(key), value) for key, value in actual.items()] == expected
    assert actual[sympy_bela.pi] == "M_PI"
    assert all(isinstance(key, sympy_bela.Basic) for key in actual)
    functions = importlib.import_module("sympy_bela.sympy.codegen.cfunctions")
    assert actual[functions.log2(sympy_bela.E)] == "M_LOG2E"
    assert actual[functions.Sqrt(2)] == "M_SQRT2"
    first = operation()
    first.clear()
    assert len(operation()) == len(reference)
    assert sympy.pi in reference
