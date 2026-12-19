"""Actuator hierarchy and native constitutive-law bindings."""

from abc import ABC, abstractmethod, update_abstractmethods

from sympy_bela import _sympy_bela as _r
from sympy_bela.sympy import S as _S

__all__ = [
    "ActuatorBase",
    "CoulombKineticFriction",
    "DuffingSpring",
    "ForceActuator",
    "LinearDamper",
    "LinearSpring",
    "TorqueActuator",
]

_act_set = _r._native_function("_slim_ph5_act_set")
_act_computed = _r._native_function("_slim_ph5_act_computed")
_act_force = _r._native_function("_slim_ph5_act_force")


class ActuatorBase(ABC):
    """Abstract base class for all actuator classes to inherit from."""


_r._native_install(ActuatorBase, "ActuatorBase")
abstractmethod(ActuatorBase.to_loads)
update_abstractmethods(ActuatorBase)


class ForceActuator(ActuatorBase):
    @property
    def force(self):
        return self._force

    @force.setter
    def force(self, force):
        _act_set(self, force, "force")

    @property
    def pathway(self):
        return self._pathway

    @pathway.setter
    def pathway(self, pathway):
        _act_set(self, pathway, "pathway")


_r._native_install(ForceActuator, "ForceActuator")
update_abstractmethods(ForceActuator)


class LinearSpring(ForceActuator):
    def __init__(self, stiffness, pathway, equilibrium_length=_S.Zero):
        pass  # Replaced by the shared method descriptor below.

    @property
    def stiffness(self):
        return self._stiffness

    @stiffness.setter
    def stiffness(self, stiffness):
        _act_set(self, stiffness, "stiffness")

    @property
    def equilibrium_length(self):
        return self._equilibrium_length

    @equilibrium_length.setter
    def equilibrium_length(self, equilibrium_length):
        _act_set(self, equilibrium_length, "equilibrium_length")

    @property
    def force(self):
        return _act_force(self, "spring")

    @force.setter
    def force(self, force):
        _act_computed()

    def __repr__(self):
        pass  # Replaced by the shared method descriptor below.


class LinearDamper(ForceActuator):
    def __init__(self, damping, pathway):
        pass  # Replaced by the shared method descriptor below.

    @property
    def damping(self):
        return self._damping

    @damping.setter
    def damping(self, damping):
        _act_set(self, damping, "damping")

    @property
    def force(self):
        return _act_force(self, "damper")

    @force.setter
    def force(self, force):
        _act_computed()

    def __repr__(self):
        pass  # Replaced by the shared method descriptor below.


class TorqueActuator(ActuatorBase):
    def __init__(self, torque, axis, target_frame, reaction_frame=None):
        pass  # Replaced by the shared method descriptor below.

    @property
    def torque(self):
        return self._torque

    @torque.setter
    def torque(self, torque):
        _act_set(self, torque, "torque")

    @property
    def axis(self):
        return self._axis

    @axis.setter
    def axis(self, axis):
        _act_set(self, axis, "axis")

    @property
    def target_frame(self):
        return self._target_frame

    @target_frame.setter
    def target_frame(self, target_frame):
        _act_set(self, target_frame, "target_frame")

    @property
    def reaction_frame(self):
        return self._reaction_frame

    @reaction_frame.setter
    def reaction_frame(self, reaction_frame):
        _act_set(self, reaction_frame, "reaction_frame")

    def to_loads(self):
        pass  # Replaced by the shared method descriptor below.

    @classmethod
    def at_pin_joint(cls, torque, pin_joint):
        pass  # Replaced by the shared method descriptor below.

    def __repr__(self):
        pass  # Replaced by the shared method descriptor below.


class DuffingSpring(ForceActuator):
    def __init__(
        self, linear_stiffness, nonlinear_stiffness, pathway, equilibrium_length=_S.Zero
    ):
        pass  # Replaced by the shared method descriptor below.

    @property
    def linear_stiffness(self):
        return self._linear_stiffness

    @linear_stiffness.setter
    def linear_stiffness(self, linear_stiffness):
        _act_set(self, linear_stiffness, "linear_stiffness")

    @property
    def nonlinear_stiffness(self):
        return self._nonlinear_stiffness

    @nonlinear_stiffness.setter
    def nonlinear_stiffness(self, nonlinear_stiffness):
        _act_set(self, nonlinear_stiffness, "nonlinear_stiffness")

    @property
    def pathway(self):
        return self._pathway

    @pathway.setter
    def pathway(self, pathway):
        _act_set(self, pathway, "pathway")

    @property
    def equilibrium_length(self):
        return self._equilibrium_length

    @equilibrium_length.setter
    def equilibrium_length(self, equilibrium_length):
        _act_set(self, equilibrium_length, "equilibrium_length")

    @property
    def force(self):
        return _act_force(self, "duffing")

    @force.setter
    def force(self, force):
        _act_set(self, force, "force")

    def __repr__(self):
        pass  # Replaced by the shared method descriptor below.


class CoulombKineticFriction(ForceActuator):
    def __init__(self, mu_k, f_n, pathway, *, v_s=None, sigma=None, mu_s=None):
        pass  # Replaced by the shared method descriptor below.

    @property
    def mu_k(self):
        return self._mu_k

    @property
    def mu_s(self):
        return self._mu_s

    @property
    def f_n(self):
        return self._f_n

    @property
    def sigma(self):
        return self._sigma

    @property
    def v_s(self):
        return self._v_s

    @property
    def force(self):
        return _act_force(self, "friction")

    @force.setter
    def force(self, force):
        _act_computed()

    def __repr__(self):
        pass  # Replaced by the shared method descriptor below.


for _class in (
    LinearSpring,
    LinearDamper,
    TorqueActuator,
    DuffingSpring,
    CoulombKineticFriction,
):
    _r._native_install(_class, _class.__name__)
    update_abstractmethods(_class)
del _class
