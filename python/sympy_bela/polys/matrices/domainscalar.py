"""SymPy's ``DomainScalar`` (``sympy.polys.matrices.domainscalar``)."""

from sympy_bela._sympy_bela import _native_install
from sympy_bela._sympy_bela.polys.matrices.domainscalar import DomainScalar

_native_install(DomainScalar, "DomainScalar")

__all__ = ["DomainScalar"]
