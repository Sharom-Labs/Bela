"""Ordinary source-layout views for the coupled PO3 state switch.

Not imported by the public modules until constructors, factories and result
publication all use the same general engine instances. No view owns a hidden
engine slot or a second mathematical store.
"""

from sympy_bela import _runtime
from sympy_bela._sympy_bela import _native_function, _native_install
from sympy_bela.core.sympify import CantSympify
from sympy_bela.polys.compatibility import IPolys
from sympy_bela.polys.domains.domainelement import DomainElement
from sympy_bela.printing.defaults import DefaultPrinting


def _property(key, name):
    return property(lambda self: _runtime.obj_property(self, key, name))


class PolyRing(DefaultPrinting, IPolys):
    __module__ = "sympy_bela.polys.rings"

    zero = property(_native_function("_slim_po3_PolyRing.zero"))
    one = property(_native_function("_slim_po3_PolyRing.one"))
    is_univariate = property(_native_function("_slim_po3_PolyRing.is_univariate"))
    is_multivariate = property(_native_function("_slim_po3_PolyRing.is_multivariate"))


class PolyElement(DomainElement, DefaultPrinting, CantSympify, dict):
    __module__ = "sympy_bela.polys.rings"
    _hash = None


# These are genuine data descriptors; instance dictionary writes to ordinary
# canonical fields (ring, domain, symbols, ngens, ...) remain ordinary writes.
for _name in (
    "is_generator",
    "is_ground",
    "is_monomial",
    "is_term",
    "is_negative",
    "is_positive",
    "is_nonnegative",
    "is_nonpositive",
    "is_zero",
    "is_one",
    "is_monic",
    "is_primitive",
    "is_linear",
    "is_quadratic",
    "is_squarefree",
    "is_irreducible",
    "is_cyclotomic",
    "LC",
    "LM",
    "LT",
):
    setattr(PolyElement, _name, _property("sympy.polys.rings.PolyElement", _name))


class FracField(DefaultPrinting):
    __module__ = "sympy_bela.polys.fields"


class FracElement(DomainElement, DefaultPrinting, CantSympify):
    __module__ = "sympy_bela.polys.fields"
    _hash = None


class PuiseuxRing:
    __module__ = "sympy_bela.polys.puiseux"
    __hash__ = None


class PuiseuxPoly:
    __module__ = "sympy_bela.polys.puiseux"
    __hash__ = None
    is_term = _property("sympy.polys.puiseux.PuiseuxPoly", "is_term")


_installed = False


def _install_family():
    """Bind all six views before a caller publishes any of them.

    Production must enable the engine's complete source family first. Keeping
    this separate from module import lets the inactive shells remain layout
    controls without accidentally binding the old carrier implementations.
    """
    global _installed
    if _installed:
        return
    for cls in (
        PolyRing,
        PolyElement,
        FracField,
        FracElement,
        PuiseuxRing,
        PuiseuxPoly,
    ):
        _native_install(cls, cls.__name__)
    # These are definition-time aliases, not forwarding functions: replacing
    # ring_new/field_new later must not replace the already-bound __call__.
    aliases = (
        (PolyRing, "__call__", PolyRing.ring_new),
        (FracField, "__call__", FracField.field_new),
        (PolyElement, "rem_ground", PolyElement.trunc_ground),
    )
    for cls, name, method in aliases:
        setattr(cls, name, method)
    # The private extension namespaces must expose the same canonical views;
    # internal Rust snapshot carrier types are not additional Python classes.
    from sympy_bela import _sympy_bela

    for cls in (
        PolyRing,
        PolyElement,
        FracField,
        FracElement,
        PuiseuxRing,
        PuiseuxPoly,
    ):
        module = cls.__module__.rsplit(".", 1)[1]
        setattr(getattr(_sympy_bela.polys, module), cls.__name__, cls)
    _installed = True
