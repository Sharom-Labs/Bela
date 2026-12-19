"""Parent clone policy, including changed constructor options."""

from _native_case_types import D, O, R, T

CASES = [
    ("PolyRing.clone", [R("ring('x,y', QQ)[0]")], {}),
    ("PolyRing.clone", [R("ring('x,y', QQ)[0]"), T("a,b")], {}),
    ("PolyRing.clone", [R("ring('x,y', QQ)[0]")], {"domain": D("ZZ")}),
    ("PolyRing.clone", [R("ring('x,y', QQ)[0]")], {"order": O("grlex")}),
]

# Source delegation/cached-call binding belongs to the same clone API group.
from _native_case_types import RG

CASES += [
    ("_slim_po3_clone_cache_enabled", [], {}),
    ("_slim_po3_clone_cache_clear", [], {}),
    ("_slim_po3_clone_unwrapped_function", [], {}),
    ("_slim_po3_clone_unwrapped_body", [[], RG("QQ[x,y]"), None, None, None], {}),
    ("PolyRing.clone", [RG("QQ[x,y]")], {}),
    ("PolyRing.clone", [RG("QQ[x,y]"), ["z"]], {}),
    ("PolyRing._clone", [RG("QQ[x,y]"), None, None, None], {}),
    ("_slim_po3_clone_unwrapped", [RG("QQ[x,y]"), None, None, None], {}),
    ("PolyRing._clone", [RG("QQ[x,y]")], {"symbols": None, "domain": None, "order": None}),
    ("PolyRing._clone", [], {"self": RG("QQ[x,y]"), "order": None, "domain": None, "symbols": None}),
    ("PolyRing._clone", [RG("QQ[x,y]")], {}),
]

from _native_case_types import X

CASES += [
    ("PolyRing.add", [RG("QQ[x]"), [X("QQ[x]", "x"), 2]], {}),
    ("PolyRing.mul", [RG("QQ[x]"), [X("QQ[x]", "x"), 2]], {}),
    ("PolyRing.add", [RG("QQ[x]")], {}),
    ("PolyRing.mul", [RG("QQ[x]")], {}),
    ("PolyRing.compose", [RG("QQ[x]"), RG("QQ[x]")], {}),
    ("PolyRing.add_gens", [RG("QQ[x]"), [R("Symbol('z')")]], {}),
    ("PolyRing.drop_to_ground", [RG("QQ[x,y]"), X("QQ[x,y]", "y")], {}),
    ("PolyElement.drop_to_ground", [X("QQ[x,y]", "x+y"), X("QQ[x,y]", "y")], {}),
]
