"""Deprecated joints-method class shell and native equation adapter."""

from sympy_bela import _sympy_bela as _r

from .kane import KanesMethod
from .method import _Methods

_jm_init = _r._native_function("_slim_ph5_jm_init")
_jm_form = _r._native_function("_slim_ph5_jm_form")

__all__ = ["JointsMethod"]


class JointsMethod(_Methods):
    def __init__(self, newtonion, *joints):
        _jm_init(self, newtonion, joints)

    def form_eoms(self, method=KanesMethod):
        return _jm_form(self, method)

    @property
    def bodies(self):
        return self._bodies

    @property
    def loads(self):
        return self._loads

    @property
    def q(self):
        return self._q

    @property
    def u(self):
        return self._u

    @property
    def kdes(self):
        return self._kdes

    @property
    def method(self):
        return self._method

    @property
    def mass_matrix(self):
        return self.method.mass_matrix

    @property
    def forcing(self):
        return self.method.forcing

    @property
    def mass_matrix_full(self):
        return self.method.mass_matrix_full

    @property
    def forcing_full(self):
        return self.method.forcing_full


_r._native_install(JointsMethod, "JointsMethod")
