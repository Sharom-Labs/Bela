"""SymPy's ``ReprPrinter`` and ``srepr``.

Printing is done in Rust (``bela_core::display::repr``); as with
``StrPrinter``, subclass methods and objects' ``_sympyrepr`` are called
back.
"""

from __future__ import annotations

import sys
from typing import Any, ClassVar

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.printer import Printer

__all__ = ["ReprPrinter", "srepr"]

_reprify = _r._native_function("slim_pr3_reprify", sys.modules[__name__])
_empty = _r._native_function("slim_pr3_repr_empty", sys.modules[__name__])


class ReprPrinter(Printer):
    printmethod = "_sympyrepr"

    _default_settings: ClassVar[dict[str, Any]] = {
        "order": None,
        "perm_cyclic": True,
    }

    def reprify(self, args, sep):
        """Prints each item in `args` and joins them with `sep`."""
        return _reprify(self, args, sep)

    def emptyPrinter(self, expr):
        """The fallback printer."""
        return _empty(self, expr)


_r._install_print_methods(ReprPrinter, "repr")


srepr = _r._native_function("srepr", sys.modules[__name__])
