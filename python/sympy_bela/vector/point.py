"""``Point``: a point in 3-D space, located relative to a parent point."""

from sympy_bela.core import Basic

from ._glue import _r, bind
from .vector import Vector

__all__ = ["Point"]


class Point(Basic):
    """A point, at ``position`` (a vector) from ``parent_point``."""

    __slots__ = ()

    def __new__(cls, name, position=Vector.zero, parent_point=None):
        return _r._vec_point(name, position, parent_point)


bind(Point, "position_wrt locate_new express_coordinates", "_name _pos _parent _root")
_r._register_more({"Point": Point})

_r._native_install(Point, "Point")
