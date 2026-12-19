"""SymPy's ``sympy.functions.special.spherical_harmonics``: ``Ynm``,
``Ynm_c`` and ``Znm``, built-in bela functions (``eval``, ``fdiff``, the
conjugate, ``expand_func`` and the rewrites are in Rust,
``bela_special::spherical_harmonics``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.functions.special._glue import _SpecialFunction

__all__ = ["Ynm", "Ynm_c", "Znm"]


class Ynm(_SpecialFunction):
    """The spherical harmonic ``Y_n^m(theta, phi)``."""

    __slots__ = ()
    _index_args = (1, 2)


class Znm(_SpecialFunction):
    """The real spherical harmonic ``Z_n^m(theta, phi)``."""

    __slots__ = ()


_r._register_more({"Ynm": Ynm, "Znm": Znm})

import sys as _f4sys

from sympy_bela import _sympy_bela as _f4

Ynm_c = _f4._native_function("Ynm_c", _f4sys.modules[__name__])
del _f4, _f4sys
