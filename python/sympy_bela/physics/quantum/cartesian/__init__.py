"""Operators and states for 1D cartesian position and momentum: class
shells over the Rust core (``bela_physics::quantum::cartesian``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.physics.quantum.operator import HermitianOperator
from sympy_bela.physics.quantum.qexpr import _method
from sympy_bela.physics.quantum.state import Bra, Ket, State

__all__ = [  # noqa: RUF022 - SymPy's order
    "XOp",
    "YOp",
    "ZOp",
    "PxOp",
    "X",
    "Y",
    "Z",
    "Px",
    "XKet",
    "XBra",
    "PxKet",
    "PxBra",
    "PositionState3D",
    "PositionKet3D",
    "PositionBra3D",
]


class XOp(HermitianOperator):
    """1D cartesian position operator."""

    _q_role = "XOp"
    _represent_PxKet = _method("_represent_PxKet")


class YOp(HermitianOperator):
    """Y cartesian coordinate operator (for 2D or 3D systems)"""

    _q_role = "YOp"


class ZOp(HermitianOperator):
    """Z cartesian coordinate operator (for 3D systems)"""

    _q_role = "ZOp"


class PxOp(HermitianOperator):
    """1D cartesian momentum operator."""

    _q_role = "PxOp"
    _represent_XKet = _method("_represent_XKet")


X = XOp("X")
Y = YOp("Y")
Z = ZOp("Z")
Px = PxOp("Px")


class XKet(Ket):
    """1D cartesian position eigenket."""

    _q_role = "XKet"

    @property
    def position(self):
        """The position of the state."""
        return self.label[0]

    _enumerate_state = _method("_enumerate_state")


class XBra(Bra):
    """1D cartesian position eigenbra."""

    _q_role = "XBra"

    @property
    def position(self):
        """The position of the state."""
        return self.label[0]


class PositionState3D(State):
    """Base class for 3D cartesian position eigenstates"""

    _q_role = "PositionState3D"

    @property
    def position_x(self):
        """The x coordinate of the state"""
        return self.label[0]

    @property
    def position_y(self):
        """The y coordinate of the state"""
        return self.label[1]

    @property
    def position_z(self):
        """The z coordinate of the state"""
        return self.label[2]


class PositionKet3D(Ket, PositionState3D):
    """3D cartesian position eigenket"""

    _q_role = "PositionKet3D"


class PositionBra3D(Bra, PositionState3D):
    """3D cartesian position eigenbra"""

    _q_role = "PositionBra3D"


class PxKet(Ket):
    """1D cartesian momentum eigenket."""

    _q_role = "PxKet"

    @property
    def momentum(self):
        """The momentum of the state."""
        return self.label[0]

    _enumerate_state = _method("_enumerate_state")


class PxBra(Bra):
    """1D cartesian momentum eigenbra."""

    _q_role = "PxBra"

    @property
    def momentum(self):
        """The momentum of the state."""
        return self.label[0]


# Shared native descriptors for the retained method shapes.
_r._native_install(PositionState3D, "PositionState3D")
_r._native_install(PxBra, "PxBra")
_r._native_install(PxKet, "PxKet")
_r._native_install(PxOp, "PxOp")
_r._native_install(XBra, "XBra")
_r._native_install(XKet, "XKet")
_r._native_install(XOp, "XOp")
_r._native_install(YOp, "YOp")
_r._native_install(ZOp, "ZOp")

# Shared class metadata getters (including inherited declaring-class semantics).
_r._native_install(PositionBra3D, "PositionBra3D")
_r._native_install(PositionKet3D, "PositionKet3D")
_r._native_install(PxBra, "PxBra")
_r._native_install(PxKet, "PxKet")
_r._native_install(XBra, "XBra")
_r._native_install(XKet, "XKet")
