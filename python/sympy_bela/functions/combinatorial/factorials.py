"""SymPy's ``sympy.functions.combinatorial.factorials``: ``factorial``,
``factorial2``, ``binomial``, ``subfactorial`` and the Pochhammer symbols, built-in bela
functions (evaluated in Rust; the Pochhammer symbols of a ``Poly`` are
``sympy_bela._sympy_bela.functions.special.pochhammer_new``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.functions.special as _sp
from sympy_bela.core.function import DefinedFunction

__all__ = [
    "CombinatorialFunction",
    "FallingFactorial",
    "RisingFactorial",
    "binomial",
    "factorial",
    "factorial2",
    "ff",
    "rf",
    "subfactorial",
]


class CombinatorialFunction(DefinedFunction):
    """Base class for the combinatorial functions."""

    __slots__ = ()


class factorial(CombinatorialFunction):
    """The factorial ``n!``, ``gamma(n + 1)``."""

    __slots__ = ()


class factorial2(CombinatorialFunction):
    """The double factorial ``n!!``."""

    __slots__ = ()


class binomial(CombinatorialFunction):
    """The binomial coefficient."""

    __slots__ = ()


class MultiFactorial(CombinatorialFunction):
    """SymPy's placeholder multifactorial: always unevaluated."""

    __slots__ = ()


class subfactorial(CombinatorialFunction):
    """The subfactorial ``!n``: the number of derangements of ``n`` items."""

    __slots__ = ()


class RisingFactorial(CombinatorialFunction):
    """The rising factorial ``rf(x, k)``."""

    __slots__ = ()
    __new__ = _sp.pochhammer_new


class FallingFactorial(CombinatorialFunction):
    """The falling factorial ``ff(x, k)``."""

    __slots__ = ()
    __new__ = _sp.pochhammer_new


rf = RisingFactorial
ff = FallingFactorial


_r._register_more(
    {
        c.__name__: c
        for c in (factorial, factorial2, binomial, subfactorial)
        + (RisingFactorial, FallingFactorial)
    }
)
