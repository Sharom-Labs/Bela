"""SymPy's ``Domain`` (``sympy.polys.domains.domain``): the base of the domain
classes, over the native ``Domain`` (``sympy_bela._sympy_bela.polys.domains``) that
holds the domain and implements its methods in Rust."""

from sympy_bela import _sympy_bela as _r
from sympy_bela._sympy_bela.polys.domains import Domain as _Domain
from sympy_bela._sympy_bela.polys.domains import _install_flags

__all__ = ["Domain"]


class Domain(_Domain):
    """The base class of polynomial domains (``ZZ``, ``QQ``, ``K[x]``, ...)."""

    __slots__ = ()
    _kind = None
    alias = None
    rep = None

    def __getattr__(self, name):
        return self._missing_attr(name)

    def log(self, a, b):
        """Returns b-base logarithm of ``a``."""
        raise NotImplementedError


def __getattr__(name):
    # As in core.numbers, defer this namespace binding to avoid the initial
    # domains/numberfields import cycle. The operation bodies are shared Rust.
    if name == "AlgebraicNumber":
        from sympy_bela.core.numbers import AlgebraicNumber

        return AlgebraicNumber
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


def _install_as(cls, receiver):
    """Install the table's ``receiver`` operations on ``cls``, a class whose
    own name another class's operations carry (the old ``FractionField``)."""
    _r._native_install(cls, receiver)
    for name, method in vars(cls).items():
        if type(method).__name__ == "native_method":
            method.__qualname__ = f"{receiver}.{name}"


class _NativeAttr:
    """An attribute of the native domain (``K.gens``, ``K.dps``, ...) that
    SymPy's class also has at class level (as ``None`` or a property)."""

    def __init__(self, name):
        self.name = name

    def __get__(self, obj, cls=None):
        if obj is None:
            return None
        return _Domain.__getattr__(obj, self.name)


def _native_attrs(cls, *names):
    for name in names:
        setattr(cls, name, _NativeAttr(name))


# is_ZZ, is_Field, ...: the domain's flags (Rust).
_install_flags(Domain)


# The shared native operations (`bela_native::ops::polys::domains`).
_r._native_install(Domain, "Domain")
