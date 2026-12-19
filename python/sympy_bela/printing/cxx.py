"""The C++ code printers: ``CXX98CodePrinter``, ``CXX11CodePrinter`` and
``CXX17CodePrinter``. The printers are Rust
(``bela_printing::code::c``); these are their classes.
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.c import C89CodePrinter, C99CodePrinter
from sympy_bela.printing.codeprinter import cxxcode

__all__ = [
    "CXX11CodePrinter",
    "CXX17CodePrinter",
    "CXX98CodePrinter",
    "cxx_code_printers",
    "cxxcode",
]


class CXX98CodePrinter(C89CodePrinter):
    pass


class CXX11CodePrinter(C99CodePrinter):
    pass


class CXX17CodePrinter(C99CodePrinter):
    pass


for _cls, _kind in [
    (CXX98CodePrinter, "cxx98"),
    (CXX11CodePrinter, "cxx11"),
    (CXX17CodePrinter, "cxx17"),
]:
    _r._install_print_methods(_cls, _kind)

cxx_code_printers = {
    "c++98": CXX98CodePrinter,
    "c++11": CXX11CodePrinter,
    "c++17": CXX17CodePrinter,
}
