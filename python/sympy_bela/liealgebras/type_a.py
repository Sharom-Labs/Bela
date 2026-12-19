"""SymPy's ``sympy/liealgebras/type_a.py``: the A series of simple Lie algebras, su(n+1)."""

from __future__ import annotations

from sympy_bela.liealgebras.cartan_type import Standard_Cartan


class TypeA(Standard_Cartan):
    """
    This class contains the information about
    the A series of simple Lie algebras, su(n+1).
    """


import sympy_bela._sympy_bela as _r

_r._native_install(TypeA, "TypeA")
