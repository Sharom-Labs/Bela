"""SymPy's SMT-LIB printer: ``SMTLibPrinter`` and ``smtlib_code``.

Printing, type inference, declarations and assertions are done in Rust
(``bela_printing::smtlib``), orchestrated by the shared native table.
The class's runtime print hooks use ``crates/bela-py/src/printing/smtlib``. The printer's ``_print_<Class>``
methods are Rust methods, so a subclass can override any of them; Rust
calls back into the subclass's methods, into objects' ``_smtlib`` and into
``log_warn``.
"""

from __future__ import annotations

import sys as _sys
from typing import Any, ClassVar

import sympy_bela._sympy_bela as _r

_smtlib_defaults = _r._native_function("slim_pr3_smtlib_defaults", _sys.modules[__name__])
_smtlib_init = _r._native_function("slim_pr3_smtlib_init", _sys.modules[__name__])
_smtlib_legal = _r._native_function("slim_pr3_smtlib_legal", _sys.modules[__name__])
_smtlib_sexpr = _r._native_function("slim_pr3_smtlib_sexpr", _sys.modules[__name__])
_smtlib_empty = _r._native_function("slim_pr3_smtlib_empty", _sys.modules[__name__])
from sympy_bela.printing.printer import Printer

__all__ = ["SMTLibPrinter", "smtlib_code"]


class _DefaultSettings:
    """``SMTLibPrinter._default_settings``, built on first use (its keys
    are classes of modules imported after this one)."""

    def __get__(self, obj, cls):
        settings = _smtlib_defaults()
        SMTLibPrinter._default_settings = settings
        return settings


class SMTLibPrinter(Printer):
    """Prints expressions as SMT-LIB S-expressions.

    The defaults are based on dReal, an automated reasoning tool for
    solving problems that can be encoded as first-order logic formulas over
    the real numbers.
    """

    printmethod = "_smtlib"

    _default_settings: ClassVar[dict[str, Any]] = _DefaultSettings()  # type: ignore[assignment]

    symbol_table: dict

    def __init__(self, settings: dict | None = None, symbol_table=None):
        Printer.__init__(self, settings or {})
        _smtlib_init(self, symbol_table)

    def _is_legal_name(self, s: str):
        return _smtlib_legal(s)

    def _s_expr(self, op: str, args: list | tuple) -> str:
        return _smtlib_sexpr(self, op, args)

    def emptyPrinter(self, expr):
        raise _smtlib_empty(expr)


_r._install_print_methods(SMTLibPrinter, "smtlib")


# Shared-table entrypoint.
smtlib_code = _r._native_function("smtlib_code", _sys.modules[__name__])
