"""SymPy's ``Printer``, the base class of the printers.

Printing is done in Rust (``crates/bela-py/src/printing``): ``_print``
dispatches as SymPy does, to the object's own ``printmethod`` (as
``_sympystr``), else to the printer's ``_print_<Class>`` method for the
first class in the object's MRO that has one, else to ``emptyPrinter``.
A printer is customized by subclassing it and defining ``_print_<Class>``
methods, or a class by defining the printer's ``printmethod``; Rust calls
back into both.
"""

from __future__ import annotations

from typing import Any, ClassVar

import sympy_bela._sympy_bela as _r

__all__ = ["Printer", "print_function", "printer_context"]

#: ``with printer_context(printer, **kwargs):`` sets entries of the
#: printer's ``_context`` for the block.
printer_context = _r.printer_context

#: ``@print_function(PrinterClass)`` gives a printing function the
#: printer's settings as its signature.
print_function = _r.print_function

#: The type of the functions ``print_function`` makes (``srepr``, ...).
_PrintFunction = _r._PrintFunction


class Printer:
    """Generic printer: SymPy's dispatch and settings, for the printers to
    build on."""

    _global_settings: ClassVar[dict[str, Any]] = {}
    _default_settings: ClassVar[dict[str, Any]] = {}
    printmethod: ClassVar[str | None] = None

    @classmethod
    def _get_initial_settings(cls):
        return _r._printer_initial_settings(cls)

    def __init__(self, settings=None):
        _r._printer_init(self, settings)

    @classmethod
    def set_global_settings(cls, **settings):
        """Set system-wide printing settings."""
        _r._printer_set_global_settings(cls, settings)

    @property
    def order(self):
        return _r._printer_order(self)

    def doprint(self, expr):
        """Returns printer's representation for expr (as a string)"""
        return _r._printer_doprint(self, expr)

    def _print(self, expr, **kwargs):
        """Internal dispatcher (see the module docstring)."""
        return _r._printer_print(self, expr, kwargs)

    def emptyPrinter(self, expr):
        return str(expr)

    def _as_ordered_terms(self, expr, order=None):
        """The terms of a sum in the given order, else the printer's."""
        return _r._printer_ordered_terms(self, expr, order)

    def _compare_pretty(self, a, b):
        """-1, 0 or 1 as ``a`` sorts before, with or after ``b`` in the
        ``'old'`` order."""
        return _r._printer_compare_pretty(a, b)
