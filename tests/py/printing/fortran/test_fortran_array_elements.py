"""Fortran code for ``ArraySymbol`` elements, against SymPy's."""

import importlib

import sympy
import sympy_bela.sympy as sympy_bela


def sub(module, name):
    return importlib.import_module(f"{module.__name__}.{name}")


def test_fcode_array_element(sympy_reference):
    def run(module):
        ae = sub(module, "tensor.array.expressions")
        Assignment = sub(module, "codegen.ast").Assignment
        y = ae.ArraySymbol("y", shape=(5,))
        x = ae.ArraySymbol("x", shape=(5,))
        Dy = ae.ArraySymbol("Dy", shape=(4,))
        i = module.Idx("i", 4)
        e = module.Eq(Dy[i], (y[i + 1] - y[i]) / (x[i + 1] - x[i]))
        return module.fcode(Assignment(e.lhs, e.rhs)), module.fcode(y[i], standard=2003)

    expected = sympy_reference.expected_value(
        ("test_fcode_array_element",), lambda: run(sympy)
    )
    assert list(run(sympy_bela)) == list(expected)
