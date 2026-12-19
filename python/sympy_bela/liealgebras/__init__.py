"""SymPy's ``sympy.liealgebras``: Cartan types, root systems and Weyl groups
of the simple Lie algebras.

The computations (roots, Cartan matrices, diagrams, Weyl group orders and
matrices) are in Rust (``bela_core::liealgebras``); the classes here keep
SymPy's names, signatures and return types.
"""

from sympy_bela.liealgebras.cartan_type import CartanType

__all__ = ["CartanType"]
