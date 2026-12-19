"""SymPy's ``sympy.polys.agca``: algebraic geometry and commutative
algebra: modules and ideals over the old polynomial rings, homomorphisms,
and finite extensions."""

from . import extensions  # noqa: F401 - the submodule, as SymPy imports it
from .homomorphisms import homomorphism

__all__ = ["homomorphism"]
