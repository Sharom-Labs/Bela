"""SymPy's ``stringPict`` and ``prettyForm``: the 2D pictures the pretty
printer builds.

The picture and its layout operations (``next``, ``stack``, ``right``,
``left``, ``below``, ``above``, ``parens``, ``render``, ...) are Rust
(``bela_printing::pretty::stringpict``); these classes add the
constructors and the operators of ``prettyForm``.
"""

from __future__ import annotations

from typing import ClassVar

import sympy_bela._sympy_bela as _r
from sympy_bela.printing._compat import sympy_deprecation_warning

__all__ = ["prettyForm", "stringPict"]

#: When set, overrides the ``wrap_line`` setting of ``render`` (SymPy's
#: test runner turns line wrapping off with it).
_GLOBAL_WRAP_LINE = None

_add_native = _r._native_function("slim_pr2.pretty.add", _r)
_mul_native = _r._native_function("slim_pr2.pretty.mul", _r)
_div_native = _r._native_function("slim_pr2.pretty.div", _r)
_pow_native = _r._native_function("slim_pr2.pretty.pow", _r)
_apply_native = _r._native_function("slim_pr2.pretty.apply", _r)


class stringPict(_r._PictBase):
    """An ASCII picture: equal-length lines and a baseline."""

    #: The special value for ``stack``: a line as wide as the widest picture.
    LINE = "line"

    def __init__(self, s, baseline=0):
        """Initialize from string. Multiline strings are centered."""
        self._set(s, baseline)


class prettyForm(stringPict):
    """A picture with a binding power (``ATOM``, ``FUNC``, ``DIV``,
    ``POW``, ``MUL``, ``ADD``, ``NEG``, ``OPEN``), which decides where
    brackets go when forms are combined."""

    ATOM, FUNC, DIV, POW, MUL, ADD, NEG, OPEN = range(8)

    simpleFunctions: ClassVar[list[str]] = ["sin", "cos", "tan"]

    def __init__(self, s, baseline=0, binding=0, unicode=None):
        """Initialize from string and binding power."""
        self._set(s, baseline, binding)
        if unicode is not None:
            sympy_deprecation_warning(
                """
                The unicode argument to prettyForm is deprecated. Only the s
                argument (the first positional argument) should be passed.
                """,
                deprecated_since_version="1.7",
                active_deprecations_target="deprecated-pretty-printing-functions",
            )
        self._unicode = unicode or s

    @property
    def unicode(self):
        sympy_deprecation_warning(
            """
            The prettyForm.unicode attribute is deprecated. Use the
            prettyForm.s attribute instead.
            """,
            deprecated_since_version="1.7",
            active_deprecations_target="deprecated-pretty-printing-functions",
        )
        return getattr(self, "_unicode", self.s)

    def __add__(self, *others):
        """A sum; a negative operand keeps its own minus sign."""
        return _add_native(self, others)

    def __truediv__(self, den, slashed=False):
        """A stacked fraction."""
        return _div_native(self, den, slashed)

    def __mul__(self, *others):
        """A product; brackets go around sums and negatives."""
        return _mul_native(self, others)

    def __pow__(self, b):
        """A power."""
        return _pow_native(self, b)

    @staticmethod
    def apply(function, *args):
        """Functions of one or more variables."""
        return _apply_native(function, *args)
