"""Live class construction and parent delegation over source fields."""

from _native_case_types import AD, AM, OB, X

module = AM(AD("QQ", "x"), 1)
receiver = OB(
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism", module, module, ring=module
)
CASES = [("PolyElement.new", [receiver, module], {})]
CASES += [
    ("PolyElement.parent", [X(domain, expression)], {})
    for domain, expression in [("ZZ[x,y]", "x+y"), ("QQ[x]", "x/2")]
]
