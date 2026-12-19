"""SymPy's ``sympy.functions.elementary.integers``: ``floor``, ``ceiling``
and ``frac``, built-in bela functions (evaluated in Rust, as are their
comparisons, ``sympy_bela._sympy_bela.functions.elementary.round_cmp``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.functions.elementary as _el
from sympy_bela.core.function import DefinedFunction

__all__ = ["RoundFunction", "ceiling", "floor", "frac"]


class RoundFunction(DefinedFunction):
    """Abstract base class for rounding functions."""

    __slots__ = ()


class floor(RoundFunction):
    """The largest integer not greater than the argument, taken separately
    for the real and imaginary parts of complex arguments."""

    __slots__ = ()
    _dir = -1

    def __lt__(self, other):
        return _el.round_cmp(self, other, "<", False)

    def __le__(self, other):
        return _el.round_cmp(self, other, "<=", False)

    def __gt__(self, other):
        return _el.round_cmp(self, other, ">", False)

    def __ge__(self, other):
        return _el.round_cmp(self, other, ">=", False)


class ceiling(RoundFunction):
    """The smallest integer not less than the argument, taken separately
    for the real and imaginary parts of complex arguments."""

    __slots__ = ()
    _dir = 1

    def __lt__(self, other):
        return _el.round_cmp(self, other, "<", False)

    def __le__(self, other):
        return _el.round_cmp(self, other, "<=", False)

    def __gt__(self, other):
        return _el.round_cmp(self, other, ">", False)

    def __ge__(self, other):
        return _el.round_cmp(self, other, ">=", False)


class frac(DefinedFunction):
    """The fractional part ``x - floor(x)``, taken separately for the
    real and imaginary parts of complex arguments."""

    __slots__ = ()

    def __lt__(self, other):
        return _el.round_cmp(self, other, "<", True)

    def __le__(self, other):
        return _el.round_cmp(self, other, "<=", True)

    def __gt__(self, other):
        return _el.round_cmp(self, other, ">", True)

    def __ge__(self, other):
        return _el.round_cmp(self, other, ">=", True)


_r._register_more({"floor": floor, "ceiling": ceiling, "frac": frac})
