"""Unbound source protocols, including ordinary constructor fields."""

from _native_case_types import AD, AM, OB, ST, T

CASES = [("PolyElement.__pos__", [value], {}) for value in [0, 5, None, [1, 2]]]
module = AM(AD("QQ", "x"), 1)
receiver = OB(
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism",
    module,
    module,
    ring=17,
    iterterms=ST(
        "_obj_attr_get", OB("sympy.polys.monomials.Monomial", (0,)), T("__iter__")
    ),
)
CASES.append(("PolyElement.__getnewargs__", [receiver], {}))
