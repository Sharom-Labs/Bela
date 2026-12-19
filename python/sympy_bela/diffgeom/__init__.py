"""Differential geometry, as ``sympy.diffgeom``: manifolds, patches and
coordinate systems, fields on them, their products and derivatives,
integral curves, and the curvature of a metric. ``sympy_bela.diffgeom.rn``
predefines R^2 and R^3. The computations are in ``bela_core::diffgeom``.
"""

from . import diffgeom as _implementation

__all__ = [
    n for n in _implementation.__all__ if not n.startswith("_") and n != "dummyfy"
]


def __getattr__(name):
    if name not in _implementation.__all__:
        raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
    value = getattr(_implementation, name)
    globals()[name] = value
    return value


def __dir__():
    return sorted(set(globals()) | set(_implementation.__all__))
