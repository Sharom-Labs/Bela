"""Ring-method delegation from mutable sparse polynomial receivers."""

from _native_case_types import DP, E, X

p = X(DP("QQ", "x"), "x**2 - 1")
q = X(DP("QQ", "x"), "x - 1")
CASES = []
for method in ("half_gcdex", "gcdex", "resultant"):
    CASES.append(("PolyElement." + method, [p, q], {}))
for method in (
    "discriminant",
    "decompose",
    "sturm",
    "gff_list",
    "sqf_part",
    "sqf_list",
    "factor_list",
):
    CASES.append(("PolyElement." + method, [p], {}))
CASES += [
    ("PolyElement.shift", [p, E("2")], {}),
    ("PolyElement.shift_list", [p, [E("2")]], {}),
    ("PolyElement.norm", [p], {}),
    ("PolyElement.sqf_norm", [p], {}),
]

alg = X(DP("QQ<sqrt(2)>", "x"), "x + sqrt(2)")
CASES += [("PolyElement.norm", [alg], {}), ("PolyElement.sqf_norm", [alg], {})]

multi = X(DP("QQ", "x", "y"), "x**2 + y")
CASES += [
    ("PolyElement.decompose", [multi], {}),
    ("PolyElement.shift", [multi, 1], {}),
    ("PolyElement.sturm", [multi], {}),
    ("PolyElement.shift_list", [multi, [1, 2]], {}),
    ("PolyElement.discriminant", [multi], {}),
    ("PolyElement.sqf_list", [p], {"all": True}),
]
