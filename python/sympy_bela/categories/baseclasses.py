"""The basic classes of category theory, as ``sympy.categories.baseclasses``:
objects, morphisms (identities, named and composite), categories and
diagrams.

They are user classes to the Rust core (``bela_core::categories``),
which builds, composes and prints them and closes diagrams under
composition. A diagram is a node over two ``Dict`` (premises and
conclusions, mapping morphisms to their properties) and the ``FiniteSet``
of its objects.
"""

from __future__ import annotations

import sys as _sys

import sympy_bela._sympy_bela as _r

_cat_get = _r._native_function("_slim_lv1_cat_get", _sys.modules[__name__])
_cat_str = _r._native_function("_slim_lv1_cat_str", _sys.modules[__name__])
from sympy_bela.containers import Dict
from sympy_bela.core import Basic, S, Symbol
from sympy_bela.core.basic import _opaque_register
from sympy_bela.sets import FiniteSet, Set
from sympy_bela.utilities.iterables import iterable

__all__ = [
    "Category",
    "Class",
    "CompositeMorphism",
    "Diagram",
    "IdentityMorphism",
    "Morphism",
    "NamedMorphism",
    "Object",
]


def _handle(cls):
    return cls.__dict__.get("_bela_class") or _opaque_register(cls)


def _attr(name):
    return property(lambda self: _cat_get(name, self))


def _str(self, printer):
    return _cat_str(self)


class _Role:
    """Tells the core the part each subclass plays (its ``_role``)."""

    _role = ""

    def __init_subclass__(cls, **kwargs):
        super().__init_subclass__(**kwargs)
        _r._cat_role(_handle(cls), cls._role)


class Class(Set):
    """The base class for any kind of class in the set-theoretic sense."""

    is_proper = False
    __new__ = Basic.__new__

    def __reduce__(self):
        return (type(self), self.args)


class Object(Symbol):
    """The base class for any kind of object in an abstract category."""

    _sympystr = _str


class Morphism(_Role, Basic):
    """The base class for any morphism in an abstract category."""

    _role = "morphism"
    domain = _attr("domain")
    codomain = _attr("codomain")

    def __new__(cls, domain, codomain):
        raise NotImplementedError(
            "Cannot instantiate Morphism.  Use derived classes instead."
        )

    def __mul__(self, other):
        return self.compose(other)


class IdentityMorphism(Morphism):
    """Represents an identity morphism."""

    _role = "identity"
    _sympystr = _str

    def __new__(cls, domain):
        return _r._cat_identity(_handle(cls), domain)


class NamedMorphism(Morphism):
    """Represents a morphism which has a name."""

    _role = "named"
    name = _attr("name")
    _sympystr = _str

    def __new__(cls, domain, codomain, name):
        return _r._cat_named(_handle(cls), domain, codomain, name)


class CompositeMorphism(Morphism):
    """Represents a morphism which is a composition of other morphisms."""

    _role = "composite"
    components = _attr("components")

    def __new__(cls, *components):
        if components and not isinstance(components[0], Morphism):
            # A list of morphisms.
            return CompositeMorphism.__new__(cls, *components[0])
        return _r._cat_composite(_handle(cls), components)


class Category(_Role, Basic):
    """An (abstract) category."""

    _role = "category"
    name = _attr("name")
    objects = _attr("objects")
    commutative_diagrams = _attr("commutative_diagrams")
    _sympystr = _str

    def __new__(cls, name, objects=S.EmptySet, commutative_diagrams=S.EmptySet):
        return _r._cat_category(_handle(cls), name, objects, commutative_diagrams)


def _morphisms(arg):
    """Premises or conclusions as the core takes them."""
    if isinstance(arg, list):
        return ("list", arg)
    if isinstance(arg, (dict, Dict)):
        props = [
            (m, FiniteSet(*p) if iterable(p) else FiniteSet(p)) for m, p in arg.items()
        ]
        return ("dict", props)
    return None


class Diagram(_Role, Basic):
    """Represents a diagram in a certain category."""

    _role = "diagram"
    premises = _attr("premises")
    conclusions = _attr("conclusions")
    objects = _attr("objects")

    def __new__(cls, *args):
        return cls._from(_r._cat_diagram(*map(_morphisms, args[:2])))

    @classmethod
    def _from(cls, parts):
        premises, conclusions, objects = parts
        return Basic.__new__(
            cls, Dict(dict(premises)), Dict(dict(conclusions)), objects
        )


_r._cat_register(
    *map(
        _handle,
        (IdentityMorphism, NamedMorphism, CompositeMorphism, Diagram, Dict, Class),
    )
)


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(Diagram, "Diagram")
_r._native_install(CompositeMorphism, "CompositeMorphism")
_r._native_install(Morphism, "Morphism")
_r._native_install(Category, "Category")
