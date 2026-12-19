"""The Maple code printer, ``MapleCodePrinter``. The printer is Rust
(``bela_printing::code::maple``); this is its class.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.codeprinter import CodePrinter

__all__ = ["MapleCodePrinter", "maple_code", "print_maple_code"]


class MapleCodePrinter(CodePrinter):
    """Printer which converts a SymPy expression into a maple code."""


_r._install_print_methods(MapleCodePrinter, "maple")


maple_code = _r._native_function("maple_code", sys.modules[__name__])


print_maple_code = _r._native_function("print_maple_code", sys.modules[__name__])
