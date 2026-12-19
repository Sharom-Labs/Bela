"""SymPy's ``sympy.polys.domains.gmpyintegerring``: ``GMPYIntegerRing`` is
``IntegerRing`` (bela has one implementation for every ground type)."""

from sympy_bela.polys.domains.integerring import IntegerRing as GMPYIntegerRing

__all__ = [
    "GMPYIntegerRing",
]
