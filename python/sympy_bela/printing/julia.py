"""The Julia code printer, ``JuliaCodePrinter``. The printer is Rust
(``bela_printing::code::matlab``); this is its class.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.codeprinter import CodePrinter

__all__ = ["JuliaCodePrinter", "julia_code", "print_julia_code"]


class JuliaCodePrinter(CodePrinter):
    """A printer to convert expressions to strings of Julia code."""

    def __init__(self, settings={}):  # noqa: B006 - SymPy's signature
        super().__init__(settings)


_r._install_print_methods(JuliaCodePrinter, "julia")
_r._native_install(JuliaCodePrinter, "JuliaCodePrinter")


julia_code = _r._native_function("julia_code", sys.modules[__name__])


print_julia_code = _r._native_function("print_julia_code", sys.modules[__name__])
