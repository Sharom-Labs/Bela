"""The Octave (and Matlab) code printer, ``OctaveCodePrinter``. The
printer is Rust (``bela_printing::code::matlab``); this is its
class.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.codeprinter import CodePrinter

__all__ = ["OctaveCodePrinter", "octave_code", "print_octave_code"]


class OctaveCodePrinter(CodePrinter):
    """A printer to convert expressions to strings of Octave/Matlab code."""

    def __init__(self, settings={}):  # noqa: B006 - SymPy's signature
        super().__init__(settings)


_r._install_print_methods(OctaveCodePrinter, "octave")
_r._native_install(OctaveCodePrinter, "OctaveCodePrinter")


octave_code = _r._native_function("octave_code", sys.modules[__name__])


print_octave_code = _r._native_function("print_octave_code", sys.modules[__name__])
