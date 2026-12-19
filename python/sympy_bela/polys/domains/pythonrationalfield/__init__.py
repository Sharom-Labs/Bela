"""SymPy's ``sympy.polys.domains.pythonrationalfield``:
``PythonRationalField`` is ``RationalField`` (bela has one implementation
for every ground type)."""

from sympy_bela.polys.domains.rationalfield import RationalField as PythonRationalField

__all__ = [
    "PythonRationalField",
]
