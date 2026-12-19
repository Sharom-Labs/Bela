"""SymPy's ``CodePrinter``, the base class of the code printers, and its
exceptions.

Printing is done in Rust (``bela_printing::code``, driven by
``crates/bela-py/src/printing/code``). The printer's ``_print_<Class>``
methods are Rust methods, so a subclass can override any of them and still
call ``super()._print_Pow(expr)``; Rust calls back into the subclass's
methods and into objects' ``printmethod``.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.str import StrPrinter

__all__ = [
    "AssignmentError",
    "CodePrinter",
    "PrintMethodNotImplementedError",
    "print_rust_code",
    "rust_code",
]


class AssignmentError(Exception):
    """Raised if an assignment variable for a loop is missing."""


class PrintMethodNotImplementedError(NotImplementedError):
    """Raised if a ``_print_*`` method is missing in the Printer."""


class CodePrinter(StrPrinter):
    """The base class for code-printing subclasses."""

    def __init__(self, settings=None):
        _r._code_init(self, settings)

    def _get_statement(self, codestring):
        """The code as a statement of the language."""
        return _r._code_helper(self, "statement", codestring)

    def _get_comment(self, text):
        """The text as a comment of the language."""
        return _r._code_helper(self, "comment", text)

    def _format_code(self, lines):
        """Formats a list of lines of code (indentation, wrapping)."""
        return _r._code_helper(self, "format", lines)

    def _rate_index_position(self, p):
        return _r._code_helper(self, "rate_index_position", (p,))

    def _sort_optimized(self, indices, expr):
        return _r._code_helper(self, "sort_optimized", (indices, expr))

    def _get_expression_indices(self, expr, assign_to):
        return _r._code_helper(self, "expression_indices", (expr, assign_to))

    def _get_loop_opening_ending(self, indices):
        return _r._code_helper(self, "loop_opening_ending", (indices,))

    def _doprint_loops(self, expr, assign_to=None):
        return _r._code_helper(self, "doprint_loops", (expr, assign_to))

    def doprint(self, expr, assign_to=None):
        """Print the expression as code, optionally assigned to
        ``assign_to`` (a name, a symbol, a ``MatrixSymbol``, or a list of
        them)."""
        return _r._code_doprint(self, expr, assign_to)


_r._install_print_methods(CodePrinter, "code")


ccode = _r._native_function("ccode", sys.modules[__name__])


print_ccode = _r._native_function("print_ccode", sys.modules[__name__])


fcode = _r._native_function("fcode", sys.modules[__name__])


print_fcode = _r._native_function("print_fcode", sys.modules[__name__])


cxxcode = _r._native_function("cxxcode", sys.modules[__name__])


rust_code = _r._native_function("rust_code", sys.modules[__name__])


print_rust_code = _r._native_function("print_rust_code", sys.modules[__name__])
