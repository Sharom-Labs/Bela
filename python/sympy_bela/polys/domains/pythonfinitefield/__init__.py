"""SymPy's ``sympy.polys.domains.pythonfinitefield``: ``PythonFiniteField``
is ``FiniteField`` (bela has one implementation for every ground type)."""

from sympy_bela.polys.domains.finitefield import FiniteField as PythonFiniteField

__all__ = [
    "PythonFiniteField",
]
