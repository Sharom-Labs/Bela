"""Private mixins shared by the biomechanics classes."""

from sympy_bela import _sympy_bela as _r
from sympy_bela import _runtime

__all__ = ["_NamedMixin"]

_KEY = "sympy.physics.biomechanics._mixin._NamedMixin"


class _NamedMixin:
    """Mixin class for adding `name` properties.

    Valid names, as will typically be used by subclasses as a suffix when
    naming automatically-instantiated symbol attributes, must be nonzero length
    strings.

    Attributes
    ==========
    name : str
        The name identifier associated with the instance. Must be a string of
        length at least 1.

    """

    @property
    def name(self) -> str:
        """The name associated with the class instance."""
        return _runtime.obj_property(self, _KEY, "name")

    @name.setter
    def name(self, name: str) -> None:
        _runtime.obj_property(self, _KEY, "name", name)


_r._native_install(_NamedMixin, "_NamedMixin")
