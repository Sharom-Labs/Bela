"""SymPy's ``sympy/liealgebras/type_g.py``: the exceptional Lie algebra G2."""

from __future__ import annotations

from sympy_bela.liealgebras.cartan_type import Standard_Cartan


class TypeG(Standard_Cartan):
    """
    This class contains the information about
    the exceptional Lie algebra G2.
    """


import sympy_bela._sympy_bela as _r

_r._native_install(TypeG, "TypeG")
