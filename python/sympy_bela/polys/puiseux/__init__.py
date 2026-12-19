"""Puiseux rings and polynomials (``sympy.polys.puiseux``), in Rust
(``sympy_bela._sympy_bela.polys.puiseux``)."""

from sympy_bela.polys._po3_views import PuiseuxPoly, PuiseuxRing, _install_family
from sympy_bela.polys.domains import QQ  # noqa: F401 - source global
from sympy_bela.polys.rings import PolyElement, PolyRing  # noqa: F401 - source globals

__all__ = ["PuiseuxPoly", "PuiseuxRing", "puiseux_ring"]

from sympy_bela import _sympy_bela as _r

_install_family()


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

puiseux_ring = _r._native_function("puiseux_ring", _sys.modules[__name__])
