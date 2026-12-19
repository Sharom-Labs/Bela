"""SymPy's ``sympy.functions.special.mathieu_functions``: the Mathieu
functions, built-in bela functions (``eval``, ``fdiff`` and the conjugate
are in Rust, ``bela_special::mathieu``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.functions.special._glue import _SpecialFunction

__all__ = ["mathieuc", "mathieucprime", "mathieus", "mathieusprime"]


class MathieuBase(_SpecialFunction):
    """Base class of the Mathieu functions ``f(a, q, z)``."""

    __slots__ = ()
    unbranched = True
    _index_args = (1, 2)


class mathieus(MathieuBase):
    """The Mathieu sine function ``S(a, q, z)``."""

    __slots__ = ()


class mathieuc(MathieuBase):
    """The Mathieu cosine function ``C(a, q, z)``."""

    __slots__ = ()


class mathieusprime(MathieuBase):
    """The derivative of the Mathieu sine function in ``z``."""

    __slots__ = ()


class mathieucprime(MathieuBase):
    """The derivative of the Mathieu cosine function in ``z``."""

    __slots__ = ()


_r._register_more(
    {c.__name__: c for c in (mathieus, mathieuc, mathieusprime, mathieucprime)}
)
