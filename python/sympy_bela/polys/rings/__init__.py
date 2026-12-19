"""Sparse polynomial rings (``sympy.polys.rings``); they run in Rust
(``sympy_bela._sympy_bela.polys.rings``; ``ring``, ``xring`` and ``vring`` are the
shared native operations)."""

from functools import reduce  # noqa: F401 - live source binding
from operator import add, mul  # noqa: F401 - live source bindings

from sympy_bela._sympy_bela import _native_function, _native_install
from sympy_bela._sympy_bela.polys.rings import *
from sympy_bela._sympy_bela.polys.rings import PolyRing, ring, vring, xring  # noqa: F401
from sympy_bela.core.expr import Expr  # noqa: F401 - source coercion class
from sympy_bela.core.symbol import Symbol  # noqa: F401 - source constructor aliases
from sympy_bela.core.sympify import sympify  # noqa: F401 - source expression rebuilding
from sympy_bela.polys._po3_views import PolyElement, PolyRing, _install_family
from sympy_bela.polys.densebasic import ninf  # noqa: F401 - SymPy's secondary export
from sympy_bela.polys.orderings import lex  # noqa: F401
from sympy_bela.polys.polyclasses import DMP  # noqa: F401 - source dense ring inputs
from sympy_bela.polys.polyoptions import Order as OrderOpt  # noqa: F401 - live source helper

_install_family()

# Publish the ring overrides before the mixin saves and restores them.
from sympy_bela.polys import compatibility as _compatibility  # noqa: F401

_compatibility.PolyRing = PolyRing

# Capture the source decorator's environment at binding time, not first call.
_clone_cache_enabled = _native_function("_slim_po3_clone_cache_enabled")()
if _clone_cache_enabled:
    from functools import _CacheInfo as _CloneCacheInfo

    _native_install(_CloneCacheInfo, "CacheInfo")
    PolyRing._clone.cache_clear = _native_function("_slim_po3_clone_cache_clear")
    PolyRing._clone.cache_info = _native_function("_slim_po3_clone_cache_info")
    PolyRing._clone.__wrapped__ = _native_function("_slim_po3_clone_unwrapped_function")()

from operator import ge, gt, le, lt  # noqa: F401 - live source comparison globals

from sympy_bela.polys.densebasic import dmp_from_dict, dmp_to_dict  # noqa: F401 - source helpers
from sympy_bela.polys.domains.domain import Domain  # noqa: F401 - live source binding
from sympy_bela.polys.domains.polynomialring import PolynomialRing  # noqa: F401 - source coercion class
from sympy_bela.polys.heuristicgcd import heugcd  # noqa: F401 - live source helper
from sympy_bela.polys.polyerrors import (
    CoercionFailed,  # noqa: F401 - live source exception
    ExactQuotientFailed,  # noqa: F401 - source pseudo-division exception
    MultivariatePolynomialError,  # noqa: F401 - live source binding
)
from sympy_bela.polys.polyutils import _dict_reorder, expr_from_dict  # noqa: F401 - live source helpers
from sympy_bela.utilities.iterables import subsets  # noqa: F401 - source symmetric polynomials
from sympy_bela.utilities.magic import pollute  # noqa: F401 - source injected factories
