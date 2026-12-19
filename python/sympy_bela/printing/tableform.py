"""SymPy's ``TableForm`` (``sympy.printing.tableform``). Its construction
and printing are Rust (``crates/bela-py/src/printing/tableform.rs``);
this is the class."""

import sys as _sys

import sympy_bela._sympy_bela as _r

_tableform_init = _r._native_function("slim_pr3_tableform_init", _sys.modules[__name__])
_tableform_str = _r._native_function("slim_pr3_tableform_str", _sys.modules[__name__])
_tableform_latex = _r._native_function("slim_pr3_tableform_latex", _sys.modules[__name__])


class TableForm:
    r"""
    Create a nice table representation of data.

    ``TableForm(data, **kwarg)``: ``data`` a list of rows (or a
    ``Matrix``), with the settings ``headings``, ``alignments``,
    ``formats``, ``wipe_zeros`` and ``pad``.
    """

    def __init__(self, data, **kwarg):
        _tableform_init(self, data, kwarg)

    def __repr__(self):
        from .str import sstr

        return sstr(self, order=None)

    def __str__(self):
        from .str import sstr

        return sstr(self, order=None)

    def as_matrix(self):
        """Returns the data of the table in Matrix form."""
        from sympy_bela.matrices.dense import Matrix

        return Matrix(self._lines)

    def as_str(self):
        # XXX obsolete ?
        return str(self)

    def as_latex(self):
        from .latex import latex

        return latex(self)

    def _sympystr(self, p):
        """Returns the string representation of 'self'."""
        return _tableform_str(self)

    def _latex(self, printer):
        """Returns the string representation of 'self'."""
        return _tableform_latex(self, printer)
