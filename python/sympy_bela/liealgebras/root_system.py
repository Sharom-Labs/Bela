"""SymPy's ``sympy/liealgebras/root_system.py``: ``RootSystem``."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Atom
from sympy_bela.liealgebras.cartan_type import CartanType  # noqa: F401 - live constructor binding


def _key(ct, method):
    """Compatibility helper for the not-yet-migrated WeylGroup methods."""
    getattr(ct, method)
    return ct.series, ct.rank()


class RootSystem(Atom):
    """Represent the root system of a simple Lie algebra

    Every simple Lie algebra has a unique root system.  To find the root
    system, we first consider the Cartan subalgebra of g, which is the maximal
    abelian subalgebra, and consider the adjoint action of g on this
    subalgebra.  There is a root system associated with this action. Now, a
    root system over a vector space V is a set of finite vectors Phi (called
    roots), which satisfy:

    1.  The roots span V
    2.  The only scalar multiples of x in Phi are x and -x
    3.  For every x in Phi, the set Phi is closed under reflection
        through the hyperplane perpendicular to x.
    4.  If x and y are roots in Phi, then the projection of y onto
        the line through x is a half-integral multiple of x.

    Now, there is a subset of Phi, which we will call Delta, such that:
    1.  Delta is a basis of V
    2.  Each root x in Phi can be written x = sum k_y y for y in Delta

    The elements of Delta are called the simple roots.
    Therefore, we see that the simple roots span the root space of a given
    simple Lie algebra.
    """


_r._native_install(RootSystem, "RootSystem")
