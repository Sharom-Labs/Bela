"""The glue shared by the ``diffgeom`` classes: their registration with
the Rust core (``bela_core::diffgeom``), argument accessors, and the
deprecated mutable containers SymPy keeps on some of them."""

import sympy_bela._sympy_bela as _r
from sympy_bela.containers import Dict
from sympy_bela.core.basic import _opaque_register
from sympy_bela.utilities.exceptions import sympy_deprecation_warning

from ._legacy import new as _native_new
from ._legacy import text as _native_str


class _DG:
    """Registers each class with the Rust core, under the name of its
    ``diffgeom`` base class."""

    def __init_subclass__(cls, **kwargs):
        super().__init_subclass__(**kwargs)
        if _r.naming._bela_module(cls) in (
            "sympy_bela.diffgeom.manifold",
            "sympy_bela.diffgeom.fields",
        ):
            # Keep the defining module until the standard naming hook records
            # its provenance and assigns SymPy's public module. The facade is
            # lazy, so assigning its name here bypasses that hook entirely.
            cls._role = None if cls.__name__.startswith("_") else cls.__name__
        if cls._role:
            _r._dg_register(cls._role, _opaque_register(cls))


def _str(self, printer):
    """``_sympystr`` of the classes printed by name."""
    return _native_str(self, printer._print)


_r._dg_register("Dict", Dict.__dict__.get("_bela_class") or _opaque_register(Dict))
_r._native_install(Dict, "Dict")


def _new(cls, *args):
    return _native_new(cls._role, args)


def _arg(i):
    """The property giving argument ``i``."""
    return property(lambda self: self.args[i])


def _warn(message, stacklevel=4):
    sympy_deprecation_warning(
        message,
        deprecated_since_version="1.7",
        active_deprecations_target="deprecated-diffgeom-mutable",
        stacklevel=stacklevel,
    )


class _deprecated_container:
    """A container holding ``message``, which reading it warns with
    (``Manifold.patches``, ...)."""

    def __init__(self, message, data):
        super().__init__(data)
        self.message = message

    def warn(self):
        _warn(self.message, stacklevel=5)

    def __iter__(self):
        self.warn()
        return super().__iter__()

    def __getitem__(self, key):
        self.warn()
        return super().__getitem__(key)

    def __contains__(self, key):
        self.warn()
        return super().__contains__(key)


class _deprecated_list(_deprecated_container, list):
    __module__ = "sympy_bela.diffgeom.diffgeom"


class _deprecated_dict(_deprecated_container, dict):
    __module__ = "sympy_bela.diffgeom.diffgeom"


_r._native_install(_deprecated_list, "_deprecated_list")
_r._native_install(_deprecated_dict, "_deprecated_dict")


class _OwnAttrs:
    """For the classes whose objects keep deprecated mutable attributes:
    as in SymPy, each construction makes a new object with attributes of
    its own, and its ``args`` are the objects it was given. An object of
    the node made later (from a container holding it) shares the
    attributes of the last one constructed."""

    @staticmethod
    def _fresh(obj, *given):
        return _r._opaque_fresh(obj, given)


class _attr:
    """The deprecated attribute ``name`` of an object made other than by
    its constructor (from a node): a new empty ``kind`` holding
    ``message``, kept on the object, as its constructor would have."""

    def __init__(self, kind, message):
        self.kind, self.message = kind, message

    def __set_name__(self, owner, name):
        self.name = name

    def __get__(self, obj, owner=None):
        if obj is None:
            return self
        value = self.kind(self.message, self.kind.__mro__[2]())
        vars(obj)[self.name] = value
        return value
