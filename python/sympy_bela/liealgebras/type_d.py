"""SymPy's ``sympy/liealgebras/type_d.py``: the D series of simple Lie algebras, so(2n)."""

from __future__ import annotations

from sympy_bela.liealgebras.cartan_type import Standard_Cartan


class TypeD(Standard_Cartan):
    """
    This class contains the information about
    the D series of simple Lie algebras, so(2n).
    """


import sympy_bela._sympy_bela as _r

_r._native_install(TypeD, "TypeD")
