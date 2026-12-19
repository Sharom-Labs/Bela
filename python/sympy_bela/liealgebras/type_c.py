"""SymPy's ``sympy/liealgebras/type_c.py``: the C series of simple Lie algebras, sp(2n)."""

from __future__ import annotations

from sympy_bela.liealgebras.cartan_type import Standard_Cartan


class TypeC(Standard_Cartan):
    """
    This class contains the information about
    the C series of simple Lie algebras, sp(2n).
    """


import sympy_bela._sympy_bela as _r

_r._native_install(TypeC, "TypeC")
