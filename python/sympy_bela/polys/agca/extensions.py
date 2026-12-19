"""SymPy's ``sympy.polys.agca.extensions``: ``MonogenicFiniteExtension``,
the domain ``K[x]/(f)``, and its ``ExtensionElement``s. The domain is a
native ``Domain`` and the arithmetic is Rust
(``sympy_bela._sympy_bela.polys.extensions``)."""

from sympy_bela._sympy_bela.polys import extensions as _ext
from sympy_bela._sympy_bela.polys.domains import _register_finite_extension
from sympy_bela._sympy_bela.polys.extensions import ExtensionElement
from sympy_bela.polys.domains.domain import Domain
from sympy_bela.polys.polyerrors import CoercionFailed  # noqa: F401 - live kernel global

__all__ = [
    "ExtElem",
    "ExtensionElement",
    "FiniteExtension",
    "MonogenicFiniteExtension",
]


class MonogenicFiniteExtension(Domain):
    """The finite extension ``K[x]/(mod)`` of the ground domain of the
    univariate ``Poly`` ``mod``."""

    __slots__ = ("__weakref__",)
    _kind = "FinExt"
    dtype = ExtensionElement

    def __init__(self, mod=None):
        _register_finite_extension(self)

    def set_domain(self, K):
        return _ext._set_domain(self, K)

    def drop(self, *symbols):
        return _ext._drop(self, list(symbols))


FiniteExtension = MonogenicFiniteExtension
ExtElem = ExtensionElement


# Shared-table operations (scaffolded by just/native/new_op.py).
from sympy_bela import _sympy_bela as _r

_r._native_install(MonogenicFiniteExtension, "MonogenicFiniteExtension")
_r._native_install(ExtensionElement, "ExtensionElement")
