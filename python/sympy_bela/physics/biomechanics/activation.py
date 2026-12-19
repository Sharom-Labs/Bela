"""Activation dynamics on the general object model."""

from abc import ABC, abstractmethod, update_abstractmethods

from sympy_bela import _sympy_bela as _r
from sympy_bela import _runtime
from sympy_bela.physics.biomechanics._mixin import _NamedMixin
from sympy_bela.physics.vector import dynamicsymbols  # noqa: F401 - live kernel global
from sympy_bela.sympy import Matrix, zeros  # noqa: F401 - live source globals

__all__ = [
    "ActivationBase",
    "FirstOrderActivationDeGroote2016",
    "ZerothOrderActivation",
]
_KEY = "sympy.physics.biomechanics.activation.ActivationBase"


class ActivationBase(ABC, _NamedMixin):
    """Abstract base class for all activation dynamics classes to inherit from."""

    __hash__ = None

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
    @abstractmethod
    def order(self):
        return _runtime.obj_property(self, _KEY, "order")

    @property
    @abstractmethod
    def state_vars(self):
        return _runtime.obj_property(self, _KEY, "state_vars")

    @property
    @abstractmethod
    def x(self):
        return _runtime.obj_property(self, _KEY, "x")

    @property
    @abstractmethod
    def input_vars(self):
        return _runtime.obj_property(self, _KEY, "input_vars")

    @property
    @abstractmethod
    def r(self):
        return _runtime.obj_property(self, _KEY, "r")

    @property
    @abstractmethod
    def constants(self):
        return _runtime.obj_property(self, _KEY, "constants")

    @property
    @abstractmethod
    def p(self):
        return _runtime.obj_property(self, _KEY, "p")

    @property
    @abstractmethod
    def M(self):
        return _runtime.obj_property(self, _KEY, "M")

    @property
    @abstractmethod
    def F(self):
        return _runtime.obj_property(self, _KEY, "F")


_r._native_install(ActivationBase, "ActivationBase")
abstractmethod(ActivationBase.with_defaults.__func__)
abstractmethod(ActivationBase.rhs)
update_abstractmethods(ActivationBase)


class ZerothOrderActivation(ActivationBase):
    """Zeroth-order activation dynamics, with excitation equal to activation."""

    @property
    def order(self):
        return _runtime.obj_property(self, _ZERO_KEY, "order")

    @property
    def state_vars(self):
        return _runtime.obj_property(self, _ZERO_KEY, "state_vars")

    @property
    def x(self):
        return _runtime.obj_property(self, _ZERO_KEY, "x")

    @property
    def input_vars(self):
        return _runtime.obj_property(self, _ZERO_KEY, "input_vars")

    @property
    def r(self):
        return _runtime.obj_property(self, _ZERO_KEY, "r")

    @property
    def constants(self):
        return _runtime.obj_property(self, _ZERO_KEY, "constants")

    @property
    def p(self):
        return _runtime.obj_property(self, _ZERO_KEY, "p")

    @property
    def M(self):
        return _runtime.obj_property(self, _ZERO_KEY, "M")

    @property
    def F(self):
        return _runtime.obj_property(self, _ZERO_KEY, "F")


_ZERO_KEY = "sympy.physics.biomechanics.activation.ZerothOrderActivation"
_r._native_install(ZerothOrderActivation, "ZerothOrderActivation")
update_abstractmethods(ZerothOrderActivation)


class FirstOrderActivationDeGroote2016(ActivationBase):
    """First-order activation dynamics based on De Groote et al., 2016."""

    @property
    def activation_time_constant(self):
        return _runtime.obj_property(self, _FIRST_KEY, "activation_time_constant")

    @activation_time_constant.setter
    def activation_time_constant(self, value):
        _runtime.obj_property(self, _FIRST_KEY, "activation_time_constant", value)

    @property
    def tau_a(self):
        return _runtime.obj_property(self, _FIRST_KEY, "tau_a")

    @property
    def deactivation_time_constant(self):
        return _runtime.obj_property(self, _FIRST_KEY, "deactivation_time_constant")

    @deactivation_time_constant.setter
    def deactivation_time_constant(self, value):
        _runtime.obj_property(self, _FIRST_KEY, "deactivation_time_constant", value)

    @property
    def tau_d(self):
        return _runtime.obj_property(self, _FIRST_KEY, "tau_d")

    @property
    def smoothing_rate(self):
        return _runtime.obj_property(self, _FIRST_KEY, "smoothing_rate")

    @smoothing_rate.setter
    def smoothing_rate(self, value):
        _runtime.obj_property(self, _FIRST_KEY, "smoothing_rate", value)

    @property
    def b(self):
        return _runtime.obj_property(self, _FIRST_KEY, "b")

    @property
    def order(self):
        return _runtime.obj_property(self, _FIRST_KEY, "order")

    @property
    def state_vars(self):
        return _runtime.obj_property(self, _FIRST_KEY, "state_vars")

    @property
    def x(self):
        return _runtime.obj_property(self, _FIRST_KEY, "x")

    @property
    def input_vars(self):
        return _runtime.obj_property(self, _FIRST_KEY, "input_vars")

    @property
    def r(self):
        return _runtime.obj_property(self, _FIRST_KEY, "r")

    @property
    def constants(self):
        return _runtime.obj_property(self, _FIRST_KEY, "constants")

    @property
    def p(self):
        return _runtime.obj_property(self, _FIRST_KEY, "p")

    @property
    def M(self):
        return _runtime.obj_property(self, _FIRST_KEY, "M")

    @property
    def F(self):
        return _runtime.obj_property(self, _FIRST_KEY, "F")


_FIRST_KEY = "sympy.physics.biomechanics.activation.FirstOrderActivationDeGroote2016"
_r._native_install(FirstOrderActivationDeGroote2016, "FirstOrderActivationDeGroote2016")
update_abstractmethods(FirstOrderActivationDeGroote2016)
