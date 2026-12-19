"""Lagrange-method state shell and native equation assembly."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.physics.mechanics.functions import _f_list_parser, msubs  # noqa: F401
from sympy_bela.physics.vector import dynamicsymbols  # noqa: F401 - live source global
from sympy_bela.sympy import Matrix, zeros  # noqa: F401 - live source bindings
from sympy_bela.utilities.iterables import iterable  # noqa: F401

from .method import _Methods

__all__ = ["LagrangesMethod"]

_init = _r._native_function("_slim_ph6_lagrange_init")
_property = _r._native_function("_slim_ph6_lagrange_property")


class LagrangesMethod(_Methods):
    def __init__(
        self,
        Lagrangian,
        qs,
        forcelist=None,
        bodies=None,
        frame=None,
        hol_coneqs=None,
        nonhol_coneqs=None,
    ):
        _init(self, Lagrangian, qs, forcelist, bodies, frame, hol_coneqs, nonhol_coneqs)

    @property
    def mass_matrix(self):
        return _property(self, "mass_matrix")

    @property
    def forcing(self):
        return _property(self, "forcing")

    @property
    def mass_matrix_full(self):
        return _property(self, "mass_matrix_full")

    @property
    def forcing_full(self):
        return _property(self, "forcing_full")

    @property
    def q(self):
        return self._q

    @property
    def u(self):
        return self._qdots

    @property
    def bodies(self):
        return self._bodies

    @property
    def forcelist(self):
        return self._forcelist

    @property
    def loads(self):
        return self._forcelist


_r._native_install(LagrangesMethod, "LagrangesMethod")
