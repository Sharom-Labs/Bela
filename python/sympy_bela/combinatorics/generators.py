"""Generators of the elements of small groups and of the Rubik's cube
groups (``sympy.combinatorics.generators``)."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela.combinatorics.permutations  # noqa: F401  (registers the classes)

__all__ = [
    "alternating",
    "cyclic",
    "dihedral",
    "rubik",
    "rubik_cube_generators",
    "symmetric",
]


symmetric = _r._native_function("symmetric", sys.modules[__name__])


cyclic = _r._native_function("cyclic", sys.modules[__name__])


alternating = _r._native_function("alternating", sys.modules[__name__])


dihedral = _r._native_function("dihedral", sys.modules[__name__])


rubik_cube_generators = _r._native_function(
    "rubik_cube_generators", sys.modules[__name__]
)


rubik = _r._native_function("rubik", sys.modules[__name__])
