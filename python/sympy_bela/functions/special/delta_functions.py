"""SymPy's ``sympy.functions.special.delta_functions``: ``DiracDelta`` and
``Heaviside``, built-in bela functions (evaluated in Rust; the constructor
is ``sympy_bela._sympy_bela.functions.special``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.functions.special as _sp
from sympy_bela.core.function import DefinedFunction

__all__ = ["DiracDelta", "Heaviside"]


class DiracDelta(DefinedFunction):
    """The Dirac delta, ``DiracDelta(x, k)`` for its ``k``-th derivative."""

    __slots__ = ()
    is_real = True


class Heaviside(DefinedFunction):
    """The Heaviside step function, ``Heaviside(x, H0=1/2)``."""

    __slots__ = ()
    is_real = True

    __new__ = _sp.heaviside_new
    pargs = property(_sp.heaviside_pargs)
    _index_args = (2,)


_r._register_more({"DiracDelta": DiracDelta, "Heaviside": Heaviside})
