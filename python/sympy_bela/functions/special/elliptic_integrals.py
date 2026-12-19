"""SymPy's ``sympy.functions.special.elliptic_integrals``: the complete and
incomplete elliptic integrals. They are built-in bela functions:
``eval``, ``fdiff``, the rewrites, series and ``evalf`` are in Rust
(``bela_special::elliptic``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.functions.special._glue import _SpecialFunction

__all__ = ["elliptic_e", "elliptic_f", "elliptic_k", "elliptic_pi"]


class elliptic_k(_SpecialFunction):
    """The complete elliptic integral of the first kind ``K(m)``."""

    __slots__ = ()


class elliptic_f(_SpecialFunction):
    """The incomplete elliptic integral of the first kind ``F(z|m)``."""

    __slots__ = ()


class elliptic_e(_SpecialFunction):
    """The elliptic integral of the second kind, ``E(z|m)`` or ``E(m)``."""

    __slots__ = ()


class elliptic_pi(_SpecialFunction):
    """The elliptic integral of the third kind, ``Pi(n; z|m)`` or
    ``Pi(n|m)``."""

    __slots__ = ()


_r._register_more(
    {
        "elliptic_k": elliptic_k,
        "elliptic_f": elliptic_f,
        "elliptic_e": elliptic_e,
        "elliptic_pi": elliptic_pi,
    }
)
