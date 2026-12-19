"""Manifolds, patches, coordinate systems (with their coordinate symbols
and transformations) and points: shells over ``bela_core::diffgeom``."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Basic, Symbol

from ._base import (
    _DG,
    _arg,
    _attr,
    _deprecated_dict,
    _deprecated_list,
    _OwnAttrs,
    _str,
)
from ._legacy import rewrite as _native_rewrite

__all__ = ["CoordSystem", "CoordinateSymbol", "Manifold", "Patch", "Point", "dummyfy"]


_PATCHES = """
            Manifold.patches is deprecated. The Manifold object is now
            immutable. Instead use a separate list to keep track of the
            patches.
            """
_COORD_SYSTEMS = """
            Patch.coord_systms is deprecated. The Patch class is now
            immutable. Instead use a separate list to keep track of coordinate
            systems.
            """
_TRANSFORMS = """
            CoordSystem.transforms is deprecated. The CoordSystem class is now
            immutable. Use the 'relations' keyword argument to the
            CoordSystems() constructor to specify relations.
            """


class Manifold(_OwnAttrs, _DG, Basic):
    """A manifold of a name and a dimension: ``Manifold('M', 2)``."""

    patches = _attr(_deprecated_list, _PATCHES)

    name, dim, _sympystr = _arg(0), _arg(1), _str


class Patch(_OwnAttrs, _DG, Basic):
    """A coordinate patch on a manifold: ``Patch('P', m)``."""

    coord_systems = _attr(_deprecated_list, _COORD_SYSTEMS)

    name, manifold, _sympystr = _arg(0), _arg(1), _str
    dim = property(lambda self: self.manifold.dim)


class CoordSystem(_OwnAttrs, _DG, Basic):
    """A coordinate system on a patch: ``CoordSystem(name, patch, symbols,
    relations)``, ``relations`` mapping a pair of system names to the
    coordinate symbols of the first and their images in the second.

    PRIVATE_FUNCTIONS: _inv_transf and _fill_gaps_in_transformations are the
    source static legacy connection helpers, exposed through the shared table.
    """

    transforms = _attr(_deprecated_dict, _TRANSFORMS)

    name, patch, relations, _sympystr = _arg(0), _arg(1), _arg(3), _str
    manifold = property(lambda self: self.patch.manifold)
    dim = property(lambda self: self.patch.dim)
    symbols = _r._native_property("sympy.diffgeom.diffgeom.CoordSystem", "symbols")


from .diffgeom import dummyfy


class CoordinateSymbol(_DG, Symbol):
    """The symbol of the coordinate ``index`` of ``coord_sys`` (one symbol
    for each system)."""

    def __getnewargs__(self):
        return (self.coord_sys, self.index)

    def __reduce__(self):
        return (_rebuild, (self.coord_sys, self.index, self._assumptions_orig))

    def _eval_rewrite(self, rule, args, **hints):
        if isinstance(rule, CoordSystem):
            return _native_rewrite(self, rule)
        return super()._eval_rewrite(rule, args, **hints)


def _rebuild(coord_sys, index, assumptions):
    return CoordinateSymbol(coord_sys, index, **assumptions)


class Point(_DG, Basic):
    """The point with coordinates ``coords`` in ``coord_sys``; its arguments
    are the system and an immutable matrix of the coordinates."""

    patch = property(lambda self: self._coord_sys.patch)
    manifold = property(lambda self: self._coord_sys.manifold)
    dim = property(lambda self: self.manifold.dim)
    free_symbols = property(lambda self: self._coords.free_symbols)


_r._native_install(Manifold, "Manifold")
_r._native_install(Patch, "Patch")
_r._native_install(CoordSystem, "CoordSystem")
_r._native_install(CoordinateSymbol, "CoordinateSymbol")
_r._native_install(Point, "DiffgeomPoint")
CoordSystem.coord_function = CoordSystem.base_scalar
CoordSystem.coord_functions = CoordSystem.base_scalars
CoordSystem.jacobian_matrix = CoordSystem.jacobian
