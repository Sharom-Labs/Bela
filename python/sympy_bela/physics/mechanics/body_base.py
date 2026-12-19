"""Mutable mechanics-body class hierarchy; behavior lives in Rust."""

from abc import ABC, abstractmethod, update_abstractmethods

from sympy_bela import _sympy_bela as _r

__all__ = ["BodyBase"]

_body_set = _r._native_function("_slim_ph5_body_set")


class BodyBase(ABC):
    @property
    def name(self):
        return self._name

    @property
    def masscenter(self):
        return self._masscenter

    @masscenter.setter
    def masscenter(self, point):
        _body_set(self, point, "masscenter")

    @property
    def mass(self):
        return self._mass

    @mass.setter
    def mass(self, mass):
        _body_set(self, mass, "mass")

    @property
    def potential_energy(self):
        return self._potential_energy

    @potential_energy.setter
    def potential_energy(self, scalar):
        _body_set(self, scalar, "potential_energy")


_r._native_install(BodyBase, "BodyBase")
for _method in (
    "kinetic_energy",
    "linear_momentum",
    "angular_momentum",
    "parallel_axis",
):
    abstractmethod(getattr(BodyBase, _method))
update_abstractmethods(BodyBase)
del _method
