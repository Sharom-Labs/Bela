"""Orienters: the rotations that orient a new coordinate system relative
to its parent (about an axis, by three body- or space-fixed angles, or by
a quaternion)."""

from sympy_bela.core import Basic, sympify

from ._glue import _r, bind

__all__ = [
    "AxisOrienter",
    "BodyOrienter",
    "Orienter",
    "QuaternionOrienter",
    "SpaceOrienter",
    "ThreeAngleOrienter",
]


class Orienter(Basic):
    """The base class of orienters."""

    # Basic.__new__ is inherited, as in SymPy; instances have a __dict__.


class AxisOrienter(Orienter):
    """A rotation by ``angle`` about ``axis`` (a vector); its matrix is
    ``rotation_matrix(system)``."""

    __slots__ = ()

    def __new__(cls, angle, axis):
        return _r._vec_new("AxisOrienter", sympify(angle), axis)


bind(AxisOrienter, props="angle axis")


class ThreeAngleOrienter(Orienter):
    """The base class of the orienters by three successive rotations."""

    __slots__ = ()

    def __new__(cls, angle1, angle2, angle3, rot_order):
        return _r._vec_new(
            cls.__name__, *map(sympify, (angle1, angle2, angle3)), rot_order
        )


bind(ThreeAngleOrienter, props="angle1 angle2 angle3 rot_order")


class BodyOrienter(ThreeAngleOrienter):
    """Three successive rotations about the axes of the rotating
    (body-fixed) system, in ``rotation_order``."""

    __slots__ = ()


class SpaceOrienter(ThreeAngleOrienter):
    """Three successive rotations about the axes of the parent
    (space-fixed) system, in ``rotation_order``."""

    __slots__ = ()


class QuaternionOrienter(Orienter):
    """The rotation of the quaternion ``q0 + q1*i + q2*j + q3*k``."""

    __slots__ = ()

    def __new__(cls, q0, q1, q2, q3):
        # Preserve this not-yet-migrated class's previous backend constructor.
        return _r._vec_new(cls.__name__, *map(sympify, (q0, q1, q2, q3)))


bind(QuaternionOrienter, props="q0 q1 q2 q3")
# These not-yet-migrated children retain their existing backend bindings.
for _cls in (AxisOrienter, ThreeAngleOrienter, QuaternionOrienter):
    bind(_cls, "rotation_matrix", "_parent_orient")
_r._register_more(
    {
        c.__name__: c
        for c in (AxisOrienter, BodyOrienter, SpaceOrienter, QuaternionOrienter)
    }
)


# Shared-table operations (scaffolded by just/native/new_op.py).
from sympy_bela import _sympy_bela as _r

_r._native_install(Orienter, "Orienter")


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(AxisOrienter, "AxisOrienter")
