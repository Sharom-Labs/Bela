"""SymPy's Cartan factory and Standard_Cartan class shells."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Atom


class CartanType_generator:
    """
    Constructor for actually creating things
    """


_r._native_install(CartanType_generator, "CartanType_generator")
CartanType = CartanType_generator()


class Standard_Cartan(Atom):
    """
    Concrete base class for Cartan types such as A4, etc

    """


_r._native_install(Standard_Cartan, "Standard_Cartan")
