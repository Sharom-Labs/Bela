"""Classical point graph and kinematics."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.physics.vector.vector import Vector  # noqa: F401 - live source global

__all__ = ["Point"]


class Point:
    # The native descriptor retains this frame for velocity diagnostics.
    def vel(self, frame):
        return _r._point_velocity(self, frame)


_r._native_install(Point, "PhysicsPoint")
Point.__repr__ = Point.__str__
