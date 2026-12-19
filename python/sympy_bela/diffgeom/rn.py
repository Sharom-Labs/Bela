"""The manifolds R^2 and R^3 with their usual coordinate systems, as
``sympy.diffgeom.rn``: ``R2_r`` (x, y) and ``R2_p`` (r, theta); ``R3_r``,
``R3_c`` (rho, psi, z) and ``R3_s`` (r, theta, phi). The coordinate
functions, base vectors and one-forms are attributes of the systems
(``R2_r.x``, ``R3_s.dphi``) and, for R^2, of the manifold and the patch.
"""

import warnings
from typing import Any

from ._legacy import rn as _native_rn
from .manifold import CoordSystem, Manifold, Patch

__all__ = ["R2", "R3", "R2_origin", "R2_p", "R2_r", "R3_c", "R3_origin", "R3_r", "R3_s", "relations_2d", "relations_3d"]  # fmt: skip


def _rn(dim):
    """R^dim, its patch, its systems and its relations, from the Rust data."""
    m = Manifold(f"R^{dim}", dim)
    patch = Patch("origin", m)
    data, rel, connections, fields = _native_rn(dim)
    relations = {(a, b): [tuple(s), tuple(e)] for a, b, s, e in rel}
    systems = [CoordSystem(n, patch, s, relations) for n, s in data]
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for i, j, coords, exprs in connections:
            systems[i].connect_to(systems[j], coords, exprs, inverse=False)
    for name, k, kind, i in fields:
        value = getattr(systems[k], "base_" + kind)(i)
        for owner in (systems[k], m, patch) if dim == 2 else (systems[k],):
            setattr(owner, name, value)
    return m, patch, systems, relations


R2: Any
R3: Any
R2, R2_origin, (R2_r, R2_p), relations_2d = _rn(2)
R3, R3_origin, (R3_r, R3_c, R3_s), relations_3d = _rn(3)
