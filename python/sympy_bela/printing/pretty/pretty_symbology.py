"""The pretty printer's symbols in Unicode and ASCII (SymPy's
``pretty_symbology``): Greek and bold letters, sub- and superscripts,
brackets and other stretchable objects, operators and atoms.

The tables and functions are Rust
(``bela_printing::pretty::symbology``). Whether Unicode is used is
a global flag, ``pretty_use_unicode()``.
"""

from __future__ import annotations

import functools
import sys
import unicodedata

import sympy_bela._sympy_bela as _r
from sympy_bela.printing._compat import sympy_deprecation_warning

__all__ = [
    "annotated",
    "center",
    "center_pad",
    "greek_unicode",
    "hobj",
    "pretty_symbol",
    "sub",
    "sup",
    "vobj",
    "xsym",
]

unicode_warnings = ""

pretty_use_unicode = _r._native_function("slim_pr2.pretty.pretty_use_unicode", sys.modules[__name__])
pretty_try_use_unicode = _r._native_function("slim_pr2.pretty.pretty_try_use_unicode", sys.modules[__name__])
xobj = _r._native_function("slim_pr2.pretty.xobj", sys.modules[__name__])
vobj = _r._native_function("slim_pr2.pretty.vobj", sys.modules[__name__])
hobj = _r._native_function("slim_pr2.pretty.hobj", sys.modules[__name__])
xsym = _r._native_function("slim_pr2.pretty.xsym", sys.modules[__name__])
pretty_atom = _r._native_function("slim_pr2.pretty.pretty_atom", sys.modules[__name__])
pretty_symbol = _r._native_function("slim_pr2.pretty.pretty_symbol", sys.modules[__name__])
annotated = _r._native_function("slim_pr2.pretty.annotated", sys.modules[__name__])
is_combining = _r._native_function("slim_pr2.pretty.is_combining", sys.modules[__name__])
center_accent = _r._native_function("slim_pr2.pretty.center_accent", sys.modules[__name__])
line_width = _r._native_function("slim_pr2.pretty.line_width", sys.modules[__name__])
is_subscriptable_in_unicode = _r._native_function("slim_pr2.pretty.is_subscriptable_in_unicode", sys.modules[__name__])
center_pad = _r._native_function("slim_pr2.pretty.center_pad", sys.modules[__name__])
center = _r._native_function("slim_pr2.pretty.center", sys.modules[__name__])

(
    greek_unicode,
    bold_unicode,
    greek_bold_unicode,
    sub,
    sup,
    atoms_table,
    root,
    frac,
    _xsym,
    _modifiers,
) = _r._native_function("slim_pr2.pretty._pretty_tables", sys.modules[__name__])()

#: The Greek letter names (``lamda`` for lambda, as Unicode spells it).
greek_letters = [k for k in greek_unicode if k.islower()][:24]

#: Name modifiers (``xdot``, ``xhat``, ``xprime``, ...), each applied to
#: the rest of the name.
modifier_dict = {m: functools.partial(_r._native_function("slim_pr2.pretty._pretty_modify", sys.modules[__name__]), m) for m in _modifiers}


def U(name):
    """The Unicode character named ``name``, or None."""
    try:
        return unicodedata.lookup(name)
    except KeyError:
        return None


def xstr(*args):
    sympy_deprecation_warning(
        """
        The sympy.printing.pretty.pretty_symbology.xstr() function is
        deprecated. Use str() instead.
        """,
        deprecated_since_version="1.7",
        active_deprecations_target="deprecated-pretty-printing-functions",
    )
    return str(*args)


def __getattr__(name):
    if name == "_use_unicode":
        return pretty_use_unicode()
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
