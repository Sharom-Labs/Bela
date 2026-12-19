"""The Fortran code printer, ``FCodePrinter``. The printer is Rust
(``bela_printing::code::fortran``); this is its class.
"""

from __future__ import annotations

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.codeprinter import CodePrinter, fcode, print_fcode

__all__ = ["FCodePrinter", "fcode", "print_fcode"]

_fortran_lead = _r._native_function("_slim_pr1_fortran_lead", _sys.modules[__name__])
_fortran_precedence_form = _r._native_function("_fortran_precedence_form", _sys.modules[__name__])


class FCodePrinter(CodePrinter):
    """The Fortran code printer (`fcode`)."""

    def parenthesize(self, item, level, strict=False):
        from sympy_bela.core.function import Function

        if isinstance(item, Function):
            item = _fortran_precedence_form(self, item)
        return super().parenthesize(item, level, strict=strict)

    @property
    def _lead(self):
        return _fortran_lead(self)


_r._install_print_methods(FCodePrinter, "fortran")
_r._native_install(FCodePrinter, "FCodePrinter")
