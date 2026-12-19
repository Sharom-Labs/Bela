"""``ParametricRegion``: a region of space given by a parametrization,
and ``parametric_region_list``, the parametric regions of an entity."""

import sys as _sys

from sympy_bela.core import Basic, Tuple

from ._glue import _r, bind

__all__ = ["ParametricRegion", "parametric_region_list"]


class ParametricRegion(Basic):
    """A region given by ``definition`` (the coordinates as functions of
    the parameters), each bound a parameter or a tuple ``(parameter,
    lower, upper)``: ``ParametricRegion((t, t**2), (t, 0, 1))``."""

    __slots__ = ()

    def __new__(cls, definition, *bounds):
        if not isinstance(definition, (tuple, Tuple)):
            definition = (definition,)
        return _r._vec_new("ParametricRegion", Tuple(*definition), *Tuple(*bounds))


bind(ParametricRegion, props="definition limits parameters dimensions")


_r._register_more({"ParametricRegion": ParametricRegion})


# The shared descriptor preserves singledispatch's published `(reg)` signature.
parametric_region_list = _r._native_function(
    "parametric_region_list", _sys.modules[__name__]
)
