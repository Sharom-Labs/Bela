"""SymPy's ``sympy.polys.domains.gmpyrationalfield``: ``GMPYRationalField``
is ``RationalField`` (bela has one implementation for every ground
type)."""

from sympy_bela.polys.domains.rationalfield import RationalField as GMPYRationalField

__all__ = [
    "GMPYRationalField",
]
