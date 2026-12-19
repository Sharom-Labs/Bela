"""SymPy's ``sympy.geometry.util``: ``intersection``, ``convex_hull``,
``closest_points``, ``farthest_points``, ``centroid``, ``are_coplanar``,
``are_similar`` and ``idiff``, computed by ``bela_geometry::util``."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r

__all__ = [
    "are_coplanar",
    "are_similar",
    "centroid",
    "closest_points",
    "convex_hull",
    "farthest_points",
    "find",
    "idiff",
    "intersection",
]

_g = _r._geom


def _ordered_points(p):
    """Return the tuple of points sorted numerically according to args"""
    return _g("_ordered_points", None, p)


import sys as _sys

intersection = _r._native_function("geometry.intersection", _sys.modules[__name__])
idiff = _r._native_function("geometry.idiff", _sys.modules[__name__])
centroid = _r._native_function("geometry.centroid", _sys.modules[__name__])
convex_hull = _r._native_function("geometry.convex_hull", _sys.modules[__name__])
are_coplanar = _r._native_function("geometry.are_coplanar", _sys.modules[__name__])
farthest_points = _r._native_function(
    "geometry.farthest_points", _sys.modules[__name__]
)
are_similar = _r._native_function("geometry.are_similar", _sys.modules[__name__])
closest_points = _r._native_function("geometry.closest_points", _sys.modules[__name__])
find = _r._native_function("geometry.find", _sys.modules[__name__])
