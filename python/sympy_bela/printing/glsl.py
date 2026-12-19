"""The GLSL code printer, ``GLSLPrinter``. The printer is Rust
(``bela_printing::code::glsl``); this is its class.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.codeprinter import CodePrinter

__all__ = ["GLSLPrinter", "glsl_code", "print_glsl"]


class GLSLPrinter(CodePrinter):
    """Rudimentary, generic GLSL printing tools."""

    def __init__(self, settings={}):  # noqa: B006 - SymPy's signature
        super().__init__(settings)


_r._install_print_methods(GLSLPrinter, "glsl")
_r._native_install(GLSLPrinter, "GLSLPrinter")


glsl_code = _r._native_function("glsl_code", sys.modules[__name__])


print_glsl = _r._native_function("print_glsl", sys.modules[__name__])
