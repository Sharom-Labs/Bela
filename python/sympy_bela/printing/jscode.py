"""The JavaScript code printer, ``JavascriptCodePrinter``. The printer is
Rust (``bela_printing::code::js``); this is its class.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.codeprinter import CodePrinter

__all__ = ["JavascriptCodePrinter", "jscode", "print_jscode"]


class JavascriptCodePrinter(CodePrinter):
    """A Printer to convert Python expressions to strings of JavaScript code"""

    def __init__(self, settings={}):  # noqa: B006 - SymPy's signature
        super().__init__(settings)


_r._install_print_methods(JavascriptCodePrinter, "js")
_r._native_install(JavascriptCodePrinter, "JavascriptCodePrinter")


jscode = _r._native_function("jscode", sys.modules[__name__])


print_jscode = _r._native_function("print_jscode", sys.modules[__name__])
