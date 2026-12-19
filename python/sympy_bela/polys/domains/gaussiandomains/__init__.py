"""SymPy's Gaussian domains ``ZZ_I`` and ``QQ_I``
(``sympy.polys.domains.gaussiandomains``)."""

from sympy_bela import _sympy_bela as _r
from sympy_bela._sympy_bela.polys.domains import (
    GaussianElement,
    GaussianInteger,
    GaussianRational,
)
from sympy_bela.polys.domains.field import Field
from sympy_bela.polys.domains.integerring import ZZ
from sympy_bela.polys.domains.rationalfield import QQ
from sympy_bela.polys.domains.ring import Ring

__all__ = [
    "QQ_I",
    "ZZ_I",
    "GaussianDomain",
    "GaussianElement",
    "GaussianInteger",
    "GaussianIntegerRing",
    "GaussianRational",
    "GaussianRationalField",
]


_r._native_install(GaussianElement, "GaussianElement")


class GaussianDomain:
    """The base of the Gaussian domains."""

    __slots__ = ()

    is_Numerical = True
    is_Exact = True
    has_assoc_Ring = True
    has_assoc_Field = True


class GaussianIntegerRing(GaussianDomain, Ring):
    """The Gaussian integers ``ZZ_I``."""

    __slots__ = ()
    _kind = "ZZ_I"
    rep = "ZZ_I"
    alias = "ZZ_I"


class GaussianRationalField(GaussianDomain, Field):
    """The Gaussian rationals ``QQ_I``."""

    __slots__ = ()
    _kind = "QQ_I"
    rep = "QQ_I"
    alias = "QQ_I"


_r._native_install(GaussianDomain, "GaussianDomain")

ZZ_I = GaussianIntegerRing()
QQ_I = GaussianRationalField()


def _constants(K, base):
    """SymPy's class constants of a Gaussian domain."""
    from sympy_bela.polys.polyclasses import DMP

    cls = type(K)
    cls.dom = base
    cls.mod = DMP([base.one, base.zero, base.one], base)
    cls.imag_unit = K(0, 1)
    cls.units = (K.one, cls.imag_unit, -K.one, -cls.imag_unit)


# Bind the source class constants to the canonical ground domains directly.
# Domain classes have not been registered during this module's initial import;
# reading K.dom here would cache wrap_dom's temporary bare native Domain.
_constants(ZZ_I, ZZ)
_constants(QQ_I, QQ)

# The source's element-class bindings; ordinary attribute lookup keeps them live.
GaussianInteger._parent = ZZ_I
GaussianRational._parent = QQ_I
