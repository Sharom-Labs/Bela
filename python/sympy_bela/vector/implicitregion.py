"""``ImplicitRegion``: a region of space given by an equation in its
variables."""

from sympy_bela.core import Basic, Tuple, sympify

from ._glue import _r, bind

__all__ = ["ImplicitRegion"]


class ImplicitRegion(Basic):
    """The points whose coordinates ``variables`` satisfy ``equation`` (an
    expression equal to zero, or an ``Eq``):
    ``ImplicitRegion((x, y), x**2 + y**2 - 4)``."""

    __slots__ = ()

    def __new__(cls, variables, equation):
        return _r._vec_new("ImplicitRegion", Tuple(*variables), sympify(equation))


bind(
    ImplicitRegion,
    "",
    "variables equation degree",
)
_r._register_more({"ImplicitRegion": ImplicitRegion})

_r._native_install(ImplicitRegion, "ImplicitRegion")

import sys as _sys

conic_coeff = _r._native_function("vector.conic_coeff", _sys.modules[__name__])
