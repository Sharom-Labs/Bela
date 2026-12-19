"""Abstract interface shared by native mechanics equation methods."""

from abc import ABC, abstractmethod, update_abstractmethods

from sympy_bela import _sympy_bela as _r


class _Methods(ABC):
    """Abstract Base Class for all methods."""


_r._native_install(_Methods, "_Methods")
for _name in (
    "q",
    "u",
    "bodies",
    "loads",
    "mass_matrix",
    "forcing",
    "mass_matrix_full",
    "forcing_full",
):
    abstractmethod(getattr(_Methods, _name))
update_abstractmethods(_Methods)
