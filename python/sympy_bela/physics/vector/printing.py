"""Vector/dynamic-symbol printer class shells and native entry points."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.interactive.printing import init_printing  # noqa: F401 - live callback used by native initializer
from sympy_bela.printing.latex import LatexPrinter
from sympy_bela.printing.pretty.pretty import PrettyPrinter
from sympy_bela.printing.str import StrPrinter

__all__ = ["init_vprinting", "vlatex", "vpprint", "vprint", "vsprint", "vsstrrepr"]


class VectorStrPrinter(StrPrinter):
    def _print_Derivative(self, e):
        return _r._vp_derivative(self, e, "str")

    def _print_Function(self, e):
        return _r._vp_function(self, e, "str", None)


class VectorStrReprPrinter(VectorStrPrinter):
    def _print_str(self, s):
        return _r._vp_repr(s)


class VectorLatexPrinter(LatexPrinter):
    def _print_Function(self, expr, exp=None):
        return _r._vp_function(self, expr, "latex", exp)

    def _print_Derivative(self, der_expr):
        return _r._vp_derivative(self, der_expr, "latex")


class VectorPrettyPrinter(PrettyPrinter):
    def _print_Derivative(self, deriv):
        return _r._vp_derivative(self, deriv, "pretty")

    def _print_Function(self, e):
        return _r._vp_function(self, e, "pretty", None)


def vprint(expr, **settings):
    return _r._vp_entry(expr, settings, "print")


def vsstrrepr(expr, **settings):
    return _r._vp_entry(expr, settings, "repr")


def vsprint(expr, **settings):
    return _r._vp_entry(expr, settings, "str")


def vpprint(expr, **settings):
    return _r._vp_entry(expr, settings, "pretty")


def vlatex(expr, **settings):
    return _r._vp_entry(expr, settings, "latex")


def init_vprinting(**kwargs):
    return _r._vp_init(kwargs)
