"""SymPy's ``StrPrinter``, ``sstr`` and ``sstrrepr``.

Printing is done in Rust (``bela_core::display::str``, driven by
``crates/bela-py/src/printing``). The printer's ``_print_<Class>`` methods
are Rust methods, so a subclass can override any of them and still call
``super()._print_Pow(expr)``; Rust calls back into the subclass's methods
and into objects' ``_sympystr``.
"""

from __future__ import annotations

import sys
from typing import Any, ClassVar

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.printer import Printer

__all__ = ["StrPrinter", "StrReprPrinter", "sstr", "sstrrepr"]

_parenthesize = _r._native_function("slim_pr3_parenthesize", sys.modules[__name__])
_stringify = _r._native_function("slim_pr3_stringify", sys.modules[__name__])
_empty = _r._native_function("slim_pr3_str_empty", sys.modules[__name__])


class StrPrinter(Printer):
    printmethod = "_sympystr"
    _default_settings: ClassVar[dict[str, Any]] = {
        "order": None,
        "full_prec": "auto",
        "sympy_integers": False,
        "abbrev": False,
        "perm_cyclic": True,
        "min": None,
        "max": None,
        "dps": None,
    }

    _relationals: ClassVar[dict[str, str]] = {}

    def parenthesize(self, item, level, strict=False):
        return _parenthesize(self, item, level, strict)

    def stringify(self, args, sep, level=0):
        return _stringify(self, args, sep, level)

    def emptyPrinter(self, expr):
        return _empty(expr)


_r._install_print_methods(StrPrinter, "str")
_r._native_install(StrPrinter, "StrPrinter")


sstr = _r._native_function("sstr", sys.modules[__name__])


class StrReprPrinter(StrPrinter):
    """(internal) -- see sstrrepr"""


_r._install_print_methods(StrReprPrinter, "strrepr")
_r._native_install(StrReprPrinter, "StrPrinter")


sstrrepr = _r._native_function("sstrrepr", sys.modules[__name__])
