"""IPolys extension points are Source pass bodies (None, without coercion)."""

from _native_case_types import OB, E, T

I = OB("sympy.polys.compatibility.IPolys")
CASES = [
    ("IPolys.drop", [I, E("x")], {}),
    ("IPolys.clone", [I], {}),
    ("IPolys.clone", [I], {"symbols": E("x"), "domain": T("not a domain"), "order": 3}),
    ("IPolys.to_ground", [I], {}),
    ("IPolys.ground_new", [I, E("x")], {}),
    ("IPolys.domain_new", [I, {"unchanged": [1]}], {}),
    ("IPolys.from_dict", [I, {T("not"): T("a polynomial")}], {}),
]
