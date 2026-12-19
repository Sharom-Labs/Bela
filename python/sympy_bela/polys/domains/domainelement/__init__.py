"""SymPy's ``DomainElement`` (``sympy.polys.domains.domainelement``)."""

from abc import ABCMeta

from sympy_bela._sympy_bela.polys import domains as _d
from sympy_bela._sympy_bela.polys.fields import FracElement
from sympy_bela._sympy_bela.polys.rings import PolyElement

__all__ = ["DomainElement"]


class DomainElement(metaclass=ABCMeta):
    """
    Represents an element of a domain.

    Mix in this trait into a class whose instances should be recognized as
    elements of a domain. Method ``parent()`` gives that domain.
    """

    __slots__ = ()


# SymPy's subclasses, which are Rust classes here.
for _cls in (
    PolyElement,
    FracElement,
    _d.ModularInteger,
    _d.GaussianElement,
    _d.Expression,
    __import__(
        "sympy_bela._sympy_bela.polys.extensions", fromlist=["ExtensionElement"]
    ).ExtensionElement,
):
    DomainElement.register(_cls)


# Shared-table operations (scaffolded by just/native/new_op.py).
from sympy_bela import _sympy_bela as _r

_r._native_install(DomainElement, "DomainElement")
