"""The Wolfram Language code printer, ``MCodePrinter``. The printer is Rust
(``bela_printing::code::mathematica``); this is its class.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.codeprinter import CodePrinter

__all__ = ["MCodePrinter", "mathematica_code"]


class MCodePrinter(CodePrinter):
    """A printer to convert Python expressions to strings of the Wolfram's
    Mathematica code"""

    def __init__(self, settings={}):  # noqa: B006 - SymPy's signature
        super().__init__(settings)


_r._install_print_methods(MCodePrinter, "mathematica")


mathematica_code = _r._native_function("mathematica_code", sys.modules[__name__])
