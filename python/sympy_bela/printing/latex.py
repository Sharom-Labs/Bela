"""SymPy's ``LatexPrinter``, ``latex``, ``print_latex`` and
``multiline_latex``.

Printing is done in Rust (``bela_printing::latex``, driven by
``crates/bela-py/src/printing/latex``). The printer's ``_print_<Class>``
methods are Rust methods, so a subclass can override any of them and still
call ``super()._print_Pow(expr)``; Rust calls back into the subclass's
methods and into objects' ``_latex``.
"""

from __future__ import annotations

import functools
import sys
from typing import Any, ClassVar

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.printer import Printer, print_function

__all__ = [
    "LatexPrinter",
    "accepted_latex_functions",
    "greek_letters_set",
    "latex",
    "latex_escape",
    "modifier_dict",
    "multiline_latex",
    "other_symbols",
    "print_latex",
    "tex_greek_dictionary",
    "translate",
]

_latex_tables = _r._native_function("slim_pr2.latex._latex_tables", _r)
_latex_modify = _r._native_function("slim_pr2.latex._latex_modify", _r)
_latex_needs = _r._native_function("slim_pr2.latex._latex_needs", _r)
_multiline_native = _r._native_function("slim_pr2.latex._multiline_latex", _r)
_parenthesize_native = _r._native_function("slim_pr2.latex.parenthesize", _r)
_name_native = _r._native_function("slim_pr2.latex.name_helper", _r)
_empty_native = _r._native_function("slim_pr2.latex.empty", _r)
_init_native = _r._native_function("slim_pr2.settings.latex", _r)

_accepted, _greeks, tex_greek_dictionary, _other, _modifiers = _latex_tables()

#: The functions printed as their LaTeX command (``\sin``).
accepted_latex_functions = list(_accepted)
greek_letters_set = frozenset(_greeks)
other_symbols = set(_other)

#: Name modifiers (``xhat``, ``abold``), each applied to the LaTeX of the
#: rest of the name.
modifier_dict = {m: functools.partial(_latex_modify, m) for m in _modifiers}

translate = _r._native_function("slim_pr2.latex.translate", sys.modules[__name__])
latex_escape = _r._native_function("latex_escape", sys.modules[__name__])


class LatexPrinter(Printer):
    printmethod = "_latex"

    _default_settings: ClassVar[dict[str, Any]] = {
        "full_prec": False,
        "fold_frac_powers": False,
        "fold_func_brackets": False,
        "fold_short_frac": None,
        "inv_trig_style": "abbreviated",
        "itex": False,
        "ln_notation": False,
        "long_frac_ratio": None,
        "mat_delim": "[",
        "mat_str": None,
        "mode": "plain",
        "mul_symbol": None,
        "order": None,
        "symbol_names": {},
        "root_notation": True,
        "mat_symbol_style": "plain",
        "imaginary_unit": "i",
        "gothic_re_im": False,
        "decimal_separator": "period",
        "perm_cyclic": True,
        "parenthesize_super": True,
        "min": None,
        "max": None,
        "diff_operator": "d",
        "adjoint_style": "dagger",
        "disable_split_super_sub": False,
    }

    def __init__(self, settings=None):
        Printer.__init__(self, settings)
        _init_native(self)

    def _add_parens(self, s) -> str:
        return r"\left({}\right)".format(s)

    def _add_parens_lspace(self, s) -> str:
        return r"\left( {}\right)".format(s)

    def parenthesize(self, item, level, is_neg=False, strict=False) -> str:
        return _parenthesize_native(self, item, level, is_neg, strict)

    def parenthesize_super(self, s):
        return _name_native("super", self, s)

    def doprint(self, expr) -> str:
        return _r._latex_doprint(self, expr)

    def _needs_brackets(self, expr) -> bool:
        return _latex_needs("brackets", expr)

    def _needs_function_brackets(self, expr) -> bool:
        return _latex_needs("function", expr)

    def _needs_mul_brackets(self, expr, first=False, last=False) -> bool:
        return _latex_needs("mul", expr, first, last)

    def _needs_add_brackets(self, expr) -> bool:
        return _latex_needs("add", expr)

    def _mul_is_clean(self, expr) -> bool:
        return _latex_needs("mul_clean", expr)

    def _pow_is_clean(self, expr) -> bool:
        return _latex_needs("pow_clean", expr)

    def _do_exponent(self, expr: str, exp):
        return expr if exp is None else r"\left(%s\right)^{%s}" % (expr, exp)

    def _split_super_sub(self, name):
        return _name_native("split", self, name)

    def _deal_with_super_sub(self, string: str, style="plain") -> str:
        return _name_native("deal", self, string, style)

    def _hprint_Function(self, func: str) -> str:
        return _name_native("function", self, func)

    def emptyPrinter(self, expr):
        return _empty_native(expr)


_r._install_print_methods(LatexPrinter, "latex")


latex = _r._native_function("latex", sys.modules[__name__])


print_latex = _r._native_function("print_latex", sys.modules[__name__])


def multiline_latex(
    lhs, rhs, terms_per_line=1, environment="align*", use_dots=False, **settings
):
    r"""A LaTeX equation ``lhs = rhs`` with the right-hand side over several
    lines, in an ``align*`` (default), ``eqnarray`` or ``IEEEeqnarray``
    environment; ``use_dots`` ends each line with ``\dots``. The other
    settings are those of ``latex``."""
    printer = LatexPrinter(**settings)
    if not hasattr(rhs, "as_ordered_terms"):
        raise AttributeError(
            f"'{type(rhs).__name__}' object has no attribute 'as_ordered_terms'"
        )
    return _multiline_native(printer, lhs, rhs, terms_per_line, environment, use_dots)
