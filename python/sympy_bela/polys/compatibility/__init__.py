"""The dense functions as methods of a polynomial ring
(``sympy.polys.compatibility``): ``R.dmp_gcd(f, g)`` converts the ring's
elements to dense polynomials, calls ``dmp_gcd(f, g, u, K)`` and converts
the result back. The methods are the shared native operations
(``bela_native::ops::polys::compat``), installed here on ``IPolys`` and on
``PolyRing``."""

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.polys.rings import PolyRing


class IPolys:
    """SymPy's mixin of the dense functions as ring methods (bela's
    ``PolyRing`` has them installed)."""


_r._native_install(IPolys, "IPolys")
# PolyRing implements these six abstract mixin extension points itself.
# Installing the mixin must not replace its existing overrides.
_overrides = {
    name: vars(PolyRing)[name]
    for name in ("drop", "clone", "to_ground", "ground_new", "domain_new", "from_dict")
    if name in vars(PolyRing)
}
_r._native_install(PolyRing, "IPolys")
for _name, _method in _overrides.items():
    setattr(PolyRing, _name, _method)
del _overrides

__all__ = ["IPolys"]
