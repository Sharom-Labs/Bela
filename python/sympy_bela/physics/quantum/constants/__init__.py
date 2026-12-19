"""Constants (like hbar) related to quantum mechanics."""

import mpmath.libmp as _mlib

from sympy_bela.core.numbers import Float, NumberSymbol
from sympy_bela.core.singleton import Singleton
from sympy_bela.printing.pretty.stringpict import prettyForm

__all__ = ["hbar", "HBar"]  # noqa: RUF022 - source order


class HBar(NumberSymbol, metaclass=Singleton):
    is_real = True
    is_positive = True
    is_negative = False
    is_irrational = True
    is_number = True

    __slots__ = ()

    def _as_mpf_val(self, prec):
        return _mlib.from_float(1.05457162e-34, prec)

    def _eval_evalf(self, prec):
        return Float._new(self._as_mpf_val(prec), prec)

    def _sympyrepr(self, printer, *args):
        return "HBar()"

    def _sympystr(self, printer, *args):
        return "hbar"

    def _pretty(self, printer, *args):
        return prettyForm(
            "\N{PLANCK CONSTANT OVER TWO PI}" if printer._use_unicode else "hbar"
        )

    def _latex(self, printer, *args):
        return r"\hbar"


hbar = HBar()


def _register():
    from sympy_bela import _sympy_bela as _r

    _r._q_hbar(HBar)


_register()
