"""The Python code printers: ``pycode``, ``PythonCodePrinter``,
``MpmathPrinter``, ``CmathPrinter`` and ``SymPyPrinter``.

The printers are Rust (``bela_printing::code::python``); these are
their classes.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.codeprinter import CodePrinter, PrintMethodNotImplementedError  # noqa: F401

__all__ = [
    "AbstractPythonCodePrinter",
    "CmathPrinter",
    "MpmathPrinter",
    "PythonCodePrinter",
    "SymPyPrinter",
    "pycode",
]


class AbstractPythonCodePrinter(CodePrinter):
    modules = None
    tab = "    "

    def _hprint_Pow(self, expr, rational=False, sqrt="math.sqrt"):
        return _r._code_hprint_pow(self, expr, rational, sqrt)


class PythonCodePrinter(AbstractPythonCodePrinter):
    pass


class MpmathPrinter(PythonCodePrinter):
    """Lambda printer for mpmath which maintains precision for floats."""


class CmathPrinter(PythonCodePrinter):
    """Printer for Python's cmath module."""


class SymPyPrinter(AbstractPythonCodePrinter):
    pass


for _cls, _kind in [
    (AbstractPythonCodePrinter, "abstract_python"),
    (PythonCodePrinter, "python"),
    (MpmathPrinter, "mpmath"),
    (CmathPrinter, "cmath"),
    (SymPyPrinter, "sympy_code"),
]:
    _r._install_print_methods(_cls, _kind)

_r._native_install(AbstractPythonCodePrinter, "AbstractPythonCodePrinter")


pycode = _r._native_function("pycode", sys.modules[__name__])
