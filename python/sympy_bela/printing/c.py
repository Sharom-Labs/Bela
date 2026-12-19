"""The C code printers: ``C89CodePrinter``, ``C99CodePrinter`` and
``C11CodePrinter``. The printers are Rust
(``bela_printing::code::c``); these are their classes.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

# Register the runtime classes used by the kernel's expression-keyed table.
from sympy_bela.codegen import cfunctions as _cfunctions  # noqa: F401
from sympy_bela.printing.codeprinter import CodePrinter, ccode, print_ccode

__all__ = [
    "C11CodePrinter",
    "C89CodePrinter",
    "C99CodePrinter",
    "c_code_printers",
    "ccode",
    "get_math_macros",
    "print_ccode",
]

get_math_macros = _r._native_function("get_math_macros", sys.modules[__name__])


class C89CodePrinter(CodePrinter):
    """The C89 code printer (`ccode(..., standard="c89")`)."""


class C99CodePrinter(C89CodePrinter):
    pass


class C11CodePrinter(C99CodePrinter):
    pass


for _cls, _kind in [
    (C89CodePrinter, "c89"),
    (C99CodePrinter, "c99"),
    (C11CodePrinter, "c11"),
]:
    _r._install_print_methods(_cls, _kind)

_r._native_install(C89CodePrinter, "C89CodePrinter")

c_code_printers = {
    "c89": C89CodePrinter,
    "c99": C99CodePrinter,
    "c11": C11CodePrinter,
}
