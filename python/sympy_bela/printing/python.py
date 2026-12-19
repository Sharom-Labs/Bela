"""``python(expr)``: the expression as Python code that builds it, with
the ``Symbol`` and ``Function`` definitions it needs. The printer is Rust
(``bela_printing::code::pyprinter``); this is its class.
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.repr import ReprPrinter
from sympy_bela.printing.str import StrPrinter

__all__ = ["PythonPrinter", "print_python", "python"]


class PythonPrinter(ReprPrinter, StrPrinter):
    """Prints an expression as the Python code that rebuilds it."""

    def __init__(self, settings=None):
        _r._code_init(self, settings)


_r._install_print_methods(PythonPrinter, "python_printer")


# The classes whose str form is valid Python.
STRPRINT = ("Add", "Infinity", "Integer", "Mul", "NegativeInfinity", "Pow")


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

python = _r._native_function("python", _sys.modules[__name__])
print_python = _r._native_function("print_python", _sys.modules[__name__])
