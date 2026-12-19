"""The R code printer, ``RCodePrinter``. The printer is Rust
(``bela_printing::code::r``); this is its class.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.codeprinter import CodePrinter

__all__ = ["RCodePrinter", "print_rcode", "rcode"]


class RCodePrinter(CodePrinter):
    """The R code printer (`rcode`)."""

    def __init__(self, settings={}):  # noqa: B006 - SymPy's signature
        super().__init__(settings)


_r._install_print_methods(RCodePrinter, "r")
_r._native_install(RCodePrinter, "RCodePrinter")


rcode = _r._native_function("rcode", sys.modules[__name__])


print_rcode = _r._native_function("print_rcode", sys.modules[__name__])
