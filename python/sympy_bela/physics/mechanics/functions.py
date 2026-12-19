"""Native mechanics utility entry points."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.sympy import (  # noqa: F401 - live source globals
    Derivative,
    Matrix,
    Mul,
    cos,
    simplify,
    sin,
    tan,
)

_validate_coordinates_impl = _r._native_function("_slim_ph5_validate_coordinates")
from sympy_bela.core.function import AppliedUndef  # noqa: F401 - live source global
from sympy_bela.physics.vector import Dyadic, Point, ReferenceFrame, Vector, dynamicsymbols  # noqa: F401 - live source globals
from sympy_bela.utilities import dict_merge  # noqa: F401 - live source global
from sympy_bela.utilities.iterables import iterable  # noqa: F401 - live source global

__all__ = [
    "Lagrangian",
    "angular_momentum",
    "find_dynamicsymbols",
    "kinetic_energy",
    "linear_momentum",
    "mechanics_printing",
    "mlatex",
    "mpprint",
    "mprint",
    "msprint",
    "msubs",
    "potential_energy",
]


find_dynamicsymbols = _r._native_function("find_dynamicsymbols", _sys.modules[__name__])

from sympy_bela.physics.vector.printing import (
    init_vprinting,  # noqa: F401 - live callback invoked by the native bridge
    vlatex,
    vpprint,
    vprint,
    vsprint,
)

mprint = vprint
msprint = vsprint
mpprint = vpprint
mlatex = vlatex


mechanics_printing = _r._native_function("mechanics_printing", _sys.modules[__name__])
linear_momentum = _r._native_function("linear_momentum", _sys.modules[__name__])
angular_momentum = _r._native_function("angular_momentum", _sys.modules[__name__])
kinetic_energy = _r._native_function("kinetic_energy", _sys.modules[__name__])
potential_energy = _r._native_function("potential_energy", _sys.modules[__name__])
Lagrangian = _r._native_function("Lagrangian", _sys.modules[__name__])
center_of_mass = _r._native_function("center_of_mass", _sys.modules[__name__])
_parse_solver = _r._native_function("_slim_ph6_parse_solver")
_solve = _r._native_function("_slim_ph6_solve")


def _validate_coordinates(
    coordinates=None,
    speeds=None,
    check_duplicates=True,
    is_dynamicsymbols=True,
    u_auxiliary=None,
):
    return _validate_coordinates_impl(
        coordinates, speeds, check_duplicates, is_dynamicsymbols, u_auxiliary
    )


def _parse_linear_solver(linear_solver):
    return _parse_solver(linear_solver, lambda A, b: _solve(A, b, linear_solver))


def inertia(frame, ixx, iyy, izz, ixy=0, iyz=0, izx=0):
    return _r._mech_moved("inertia", (frame, ixx, iyy, izz, ixy, iyz, izx))


def inertia_of_point_mass(mass, pos_vec, frame):
    return _r._mech_moved("inertia_of_point_mass", (mass, pos_vec, frame))


def gravity(acceleration, *bodies):
    return _r._mech_moved("gravity", (acceleration, *bodies))


# Shared-table operations (scaffolded by just/native/new_op.py).
msubs = _r._native_function("msubs", _sys.modules[__name__])
_crawl = _r._native_function("_crawl", _sys.modules[__name__])
_sub_func = _r._native_function("_sub_func", _sys.modules[__name__])
_tan_repl_func = _r._native_function("_tan_repl_func", _sys.modules[__name__])
_fraction_decomp = _r._native_function("_fraction_decomp", _sys.modules[__name__])
_smart_subs = _r._native_function("_smart_subs", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
_f_list_parser = _r._native_function("_f_list_parser", _sys.modules[__name__])
