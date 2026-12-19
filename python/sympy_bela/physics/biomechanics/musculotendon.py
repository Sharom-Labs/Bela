"""Musculotendon models (``sympy.physics.biomechanics.musculotendon``).

The formulations are the engine's; these classes are views over it."""

from abc import abstractmethod, update_abstractmethods
from enum import IntEnum, unique

from sympy_bela import _sympy_bela as _r
from sympy_bela import _runtime
from sympy_bela.physics.biomechanics._mixin import _NamedMixin
from sympy_bela.physics.biomechanics.activation import ActivationBase  # noqa: F401 - live kernel global
from sympy_bela.physics.biomechanics.curve import (
    CharacteristicCurveCollection,
    FiberForceLengthActiveDeGroote2016,
    FiberForceLengthPassiveDeGroote2016,
    FiberForceLengthPassiveInverseDeGroote2016,
    FiberForceVelocityDeGroote2016,
    FiberForceVelocityInverseDeGroote2016,
    TendonForceLengthDeGroote2016,
    TendonForceLengthInverseDeGroote2016,
)
from sympy_bela.physics.mechanics.actuator import ForceActuator

__all__ = [
    "MusculotendonBase",
    "MusculotendonDeGroote2016",
    "MusculotendonFormulation",
]


@unique
class MusculotendonFormulation(IntEnum):
    """Enumeration of types of musculotendon dynamics formulations."""

    RIGID_TENDON = 0
    FIBER_LENGTH_EXPLICIT = 1
    TENDON_FORCE_EXPLICIT = 2
    FIBER_LENGTH_IMPLICIT = 3
    TENDON_FORCE_IMPLICIT = 4

    def __str__(self):
        return str(self.value)


_DEFAULT_MUSCULOTENDON_FORMULATION = MusculotendonFormulation.RIGID_TENDON
_KEY = "sympy.physics.biomechanics.musculotendon.MusculotendonBase"


class MusculotendonBase(ForceActuator, _NamedMixin):
    """Abstract base class for all musculotendon classes to inherit from."""

    @property
    def tendon_slack_length(self):
        return _runtime.obj_property(self, _KEY, "tendon_slack_length")

    @property
    def l_T_slack(self):
        return _runtime.obj_property(self, _KEY, "l_T_slack")

    @property
    def peak_isometric_force(self):
        return _runtime.obj_property(self, _KEY, "peak_isometric_force")

    @property
    def F_M_max(self):
        return _runtime.obj_property(self, _KEY, "F_M_max")

    @property
    def optimal_fiber_length(self):
        return _runtime.obj_property(self, _KEY, "optimal_fiber_length")

    @property
    def l_M_opt(self):
        return _runtime.obj_property(self, _KEY, "l_M_opt")

    @property
    def maximal_fiber_velocity(self):
        return _runtime.obj_property(self, _KEY, "maximal_fiber_velocity")

    @property
    def v_M_max(self):
        return _runtime.obj_property(self, _KEY, "v_M_max")

    @property
    def optimal_pennation_angle(self):
        return _runtime.obj_property(self, _KEY, "optimal_pennation_angle")

    @property
    def alpha_opt(self):
        return _runtime.obj_property(self, _KEY, "alpha_opt")

    @property
    def fiber_damping_coefficient(self):
        return _runtime.obj_property(self, _KEY, "fiber_damping_coefficient")

    @property
    def beta(self):
        return _runtime.obj_property(self, _KEY, "beta")

    @property
    def activation_dynamics(self):
        return _runtime.obj_property(self, _KEY, "activation_dynamics")

    @property
    def excitation(self):
        return _runtime.obj_property(self, _KEY, "excitation")

    @property
    def e(self):
        return _runtime.obj_property(self, _KEY, "e")

    @property
    def activation(self):
        return _runtime.obj_property(self, _KEY, "activation")

    @property
    def a(self):
        return _runtime.obj_property(self, _KEY, "a")

    @property
    def musculotendon_dynamics(self):
        return _runtime.obj_property(self, _KEY, "musculotendon_dynamics")

    @property
    def state_vars(self):
        return _runtime.obj_property(self, _KEY, "state_vars")

    @property
    def x(self):
        return _runtime.obj_property(self, _KEY, "x")

    @property
    def input_vars(self):
        return _runtime.obj_property(self, _KEY, "input_vars")

    @property
    def r(self):
        return _runtime.obj_property(self, _KEY, "r")

    @property
    def constants(self):
        return _runtime.obj_property(self, _KEY, "constants")

    @property
    def p(self):
        return _runtime.obj_property(self, _KEY, "p")

    @property
    def M(self):
        return _runtime.obj_property(self, _KEY, "M")

    @property
    def F(self):
        return _runtime.obj_property(self, _KEY, "F")


_r._native_install(MusculotendonBase, "MusculotendonBase")
abstractmethod(MusculotendonBase.curves)
update_abstractmethods(MusculotendonBase)


class MusculotendonDeGroote2016(MusculotendonBase):
    """Musculotendon model using the curves of De Groote et al., 2016."""

    curves = CharacteristicCurveCollection(
        tendon_force_length=TendonForceLengthDeGroote2016,
        tendon_force_length_inverse=TendonForceLengthInverseDeGroote2016,
        fiber_force_length_passive=FiberForceLengthPassiveDeGroote2016,
        fiber_force_length_passive_inverse=FiberForceLengthPassiveInverseDeGroote2016,
        fiber_force_length_active=FiberForceLengthActiveDeGroote2016,
        fiber_force_velocity=FiberForceVelocityDeGroote2016,
        fiber_force_velocity_inverse=FiberForceVelocityInverseDeGroote2016,
    )


_r._native_install(MusculotendonDeGroote2016, "MusculotendonDeGroote2016")
update_abstractmethods(MusculotendonDeGroote2016)
