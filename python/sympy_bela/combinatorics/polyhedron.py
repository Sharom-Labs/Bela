"""Polyhedra and the Platonic solids (``sympy.combinatorics.polyhedron``).

A ``Polyhedron`` is a ``Basic`` over its corners, faces and rotation
permutations; its current arrangement of corners is per-object state.
Canonical faces, edges, rotations and the solids' rotation groups are
computed in Rust.
"""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.combinatorics.perm_groups import PermutationGroup
from sympy_bela.combinatorics.permutations import Permutation as Perm
from sympy_bela.core import Basic, Tuple
from sympy_bela.sets import FiniteSet
from sympy_bela.utilities.iterables import flatten, minlex, unflatten  # noqa: F401 - SymPy's names here

_comb_poly_minlex = _r._native_function("comb_poly_minlex", sys.modules[__name__])
_comb_poly_array_form = _r._native_function("comb_poly_array_form", sys.modules[__name__])
_comb_poly_edges = _r._native_function("comb_poly_edges", sys.modules[__name__])
_comb_poly_rotate = _r._native_function("comb_poly_rotate", sys.modules[__name__])
_comb_poly_solid = _r._native_function("comb_poly_solid", sys.modules[__name__])

__all__ = [
    "Polyhedron",
    "cube",
    "cube_faces",
    "dodecahedron",
    "dodecahedron_faces",
    "icosahedron",
    "icosahedron_faces",
    "octahedron",
    "octahedron_faces",
    "tetrahedron",
    "tetrahedron_faces",
]


class Polyhedron(Basic):
    """A polyhedron: corners, faces (each kept in its canonical rotation)
    and the permutations of the corners that rotate it."""

    __slots__ = ("_corners", "_edges", "_faces", "_pgroup")

    def __new__(cls, corners, faces=(), pgroup=()):
        faces = [_comb_poly_minlex(f) for f in faces]
        corners, faces, pgroup = args = [Tuple(*a) for a in (corners, faces, pgroup)]
        obj = Basic.__new__(cls, *args)
        if pgroup and pgroup[0].size != len(corners):
            raise ValueError("Permutation size unequal to number of corners.")
        obj._init()
        return obj

    def _init(self):
        corners, faces, pgroup = self.args
        self._corners = tuple(corners)
        self._faces = FiniteSet(*faces)
        self._pgroup = PermutationGroup(list(pgroup) or [Perm(range(len(corners)))])
        self._edges = None

    def copy(self):
        """A new polyhedron with the original corner arrangement."""
        return self.func(*self.args)

    def _state(self):
        try:
            self._faces  # noqa: B018
        except AttributeError:
            self._init()
        return self

    @property
    def corners(self):
        return self._state()._corners

    vertices = corners

    @property
    def array_form(self):
        return _comb_poly_array_form(self.args[0], self.corners)

    @property
    def cyclic_form(self):
        return Perm._af_new(self.array_form).cyclic_form

    @property
    def size(self):
        return len(self.corners)

    @property
    def faces(self):
        return self._state()._faces

    @property
    def pgroup(self):
        return self._state()._pgroup

    @property
    def edges(self):
        self._state()
        if self._edges is None:
            self._edges = FiniteSet(*_comb_poly_edges(self.args[1]))
        return self._edges


def _solid(name):
    n, faces, pgroup = _comb_poly_solid(name)
    return Polyhedron(range(n), faces, pgroup), [tuple(f) for f in faces]


def _pgroup_calcs():
    """The five solids and their faces, computed from the cube's and
    dodecahedron's rotations."""
    solids = [
        _solid(n)
        for n in ("tetrahedron", "cube", "octahedron", "dodecahedron", "icosahedron")
    ]
    return tuple(s for s, _ in solids) + tuple(f for _, f in solids)


tetrahedron, cube, octahedron, dodecahedron, icosahedron = _pgroup_calcs()[:5]
tetrahedron_faces = [tuple(arg) for arg in tetrahedron.faces]
cube_faces = [tuple(arg) for arg in cube.faces]
octahedron_faces = [tuple(arg) for arg in octahedron.faces]
dodecahedron_faces = [tuple(arg) for arg in dodecahedron.faces]
icosahedron_faces = [tuple(arg) for arg in icosahedron.faces]

_r._native_install(Polyhedron, "Polyhedron")
