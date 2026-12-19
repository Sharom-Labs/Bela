"""SymPy's ``sympy.polys.numberfields``: algebraic number fields."""

# Orders and ideals are made of DomainMatrix objects, whose classes register
# on import.
import sympy_bela.polys.matrices  # noqa: F401
from sympy_bela.polys import minimal_polynomial
from sympy_bela.polys import minpoly as _minpoly_function

# The `minpoly` submodule is imported here, then the name rebound to the
# function, so that importing the submodule later (by its path) cannot
# rebind the package's `minpoly` to the module (as in SymPy).
from . import minpoly as _minpoly_module  # noqa: F401
from .basis import round_two
from .galoisgroups import galois_group
from .primes import prime_decomp, prime_valuation
from .subfield import field_isomorphism, primitive_element, to_number_field
from .utilities import isolate

minpoly = _minpoly_function

__all__ = [
    "field_isomorphism",
    "galois_group",
    "isolate",
    "minimal_polynomial",
    "minpoly",
    "prime_decomp",
    "prime_valuation",
    "primitive_element",
    "round_two",
    "to_number_field",
]
