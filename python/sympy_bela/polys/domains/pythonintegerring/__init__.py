"""SymPy's ``sympy.polys.domains.pythonintegerring``: ``PythonIntegerRing``
is ``IntegerRing`` (bela has one implementation for every ground type)."""

from sympy_bela.polys.domains.integerring import IntegerRing as PythonIntegerRing

__all__ = [
    "PythonIntegerRing",
]
