"""SymPy's ``sympy/liealgebras/type_b.py``: the B series of simple Lie algebras."""

from __future__ import annotations

from sympy_bela.liealgebras.cartan_type import Standard_Cartan


class TypeB(Standard_Cartan):
    """
    This class contains the information about
    the B series of simple Lie algebras.
    """


import sympy_bela._sympy_bela as _r

_r._native_install(TypeB, "TypeB")
