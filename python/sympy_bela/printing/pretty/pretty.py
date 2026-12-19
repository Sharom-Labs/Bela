"""SymPy's ``PrettyPrinter``, ``pretty``, ``pretty_print`` (``pprint``) and
``pager_print``: expressions as 2D pictures in Unicode or ASCII.

Printing is done in Rust (``bela_printing::pretty``, driven by
``crates/bela-py/src/printing/pretty``). The printer's ``_print_<Class>``
methods are Rust methods, so a subclass can override any of them and still
call ``super()._print_Pow(expr)``; Rust calls back into the subclass's
methods and into objects' ``_pretty``.
"""

from __future__ import annotations

import sys
from typing import Any, ClassVar

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.pretty.pretty_symbology import (
    pretty_try_use_unicode,
    pretty_use_unicode,
)
from sympy_bela.printing.pretty.stringpict import prettyForm, stringPict
from sympy_bela.printing.printer import Printer

__all__ = [
    "PrettyPrinter",
    "pager_print",
    "pprint",
    "pprint_try_use_unicode",
    "pprint_use_unicode",
    "pretty",
    "prettyForm",
    "pretty_print",
    "stringPict",
]

# rename for usage from outside
pprint_use_unicode = pretty_use_unicode
pprint_try_use_unicode = pretty_try_use_unicode

_sequence_native = _r._native_function("slim_pr2.pretty.sequence", _r)
_join_native = _r._native_function("slim_pr2.pretty.join", _r)
_vector_native = _r._native_function("slim_pr2.pretty.vector", _r)
_vseparator_native = _r._native_function("slim_pr2.pretty.vseparator", _r)
_helper_native = _r._native_function("slim_pr2.pretty.helper_function", _r)
_object_native = _r._native_function("slim_pr2.pretty.object", _r)
_unicode_native = _r._native_function("slim_pr2.settings.use_unicode", _r)
_init_native = _r._native_function("slim_pr2.settings.pretty", _r)


class PrettyPrinter(Printer):
    """Printer, which converts an expression into 2D ASCII-art figure."""

    printmethod = "_pretty"

    _default_settings: ClassVar[dict[str, Any]] = {
        "order": None,
        "full_prec": "auto",
        "use_unicode": None,
        "wrap_line": True,
        "num_columns": None,
        "use_unicode_sqrt_char": True,
        "root_notation": True,
        "mat_symbol_style": "plain",
        "imaginary_unit": "i",
        "perm_cyclic": True,
    }

    def __init__(self, settings=None):
        Printer.__init__(self, settings)
        _init_native(self)

    def emptyPrinter(self, expr):
        return prettyForm(str(expr))

    @property
    def _use_unicode(self):
        return _unicode_native(self)

    def doprint(self, expr):
        return self._print(expr).render(**self._settings)

    def _print_seq(
        self,
        seq,
        left=None,
        right=None,
        delimiter=", ",
        parenthesize=None,
        ifascii_nougly=True,
    ):
        return _sequence_native(
            self, seq, left, right, delimiter, parenthesize, ifascii_nougly
        )

    def join(self, delimiter, args):
        return _join_native(delimiter, args)

    def _hprint_vec(self, v):
        return _vector_native(v)

    def _hprint_vseparator(
        self, p1, p2, left=None, right=None, delimiter="", ifascii_nougly=False
    ):
        return _vseparator_native(
            self, p1, p2, left, right, delimiter, ifascii_nougly
        )

    def _print_matrix_contents(self, e):
        return _object_native("matrix_contents", self, e)

    def _helper_print_function(
        self,
        func,
        args,
        sort=False,
        func_name=None,
        delimiter=", ",
        elementwise=False,
        left="(",
        right=")",
    ):
        return _helper_native(
            self, func, args, sort, func_name, delimiter, elementwise, left, right
        )


_r._install_print_methods(PrettyPrinter, "pretty")


pretty = _r._native_function("pretty", sys.modules[__name__])


pretty_print = _r._native_function("pretty_print", sys.modules[__name__])


pprint = pretty_print


def pager_print(expr, **settings):
    """Prints expr using the pager, in pretty form, without wrapping lines
    (unless ``num_columns`` is given). Parameters are the same as for
    ``pretty_print``."""
    from locale import getpreferredencoding
    from pydoc import pager

    if "num_columns" not in settings:
        settings["num_columns"] = 500000  # disable line wrap
    pager(pretty(expr, **settings).encode(getpreferredencoding()))
