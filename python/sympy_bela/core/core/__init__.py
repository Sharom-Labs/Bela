"""Registry objects, as in SymPy's core.core."""

from sympy_bela import _sympy_bela as _native


class Registry:
    """
    Base class for registry objects.

    Registries map a name to an object using attribute notation. Registry
    classes behave singletonically: all their instances share the same state,
    which is stored in the class object.

    All subclasses should set ``__slots__ = ()``.
    """

    __slots__ = ()


_native._native_install(Registry, "Registry")
