"""SymPy's ``sympy.polys.domains.gmpyfinitefield``: ``GMPYFiniteField`` is
``FiniteField`` (bela has one implementation for every ground type)."""

from sympy_bela.polys.domains.finitefield import FiniteField as GMPYFiniteField

__all__ = [
    "GMPYFiniteField",
]
