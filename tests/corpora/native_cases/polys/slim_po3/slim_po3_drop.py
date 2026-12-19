"""Parent generator removal through the shared operation table."""
from _native_case_types import RG, X

CASES = [
    ("PolyRing.drop", [RG("QQ[x,y]"), *generators], {})
    for generators in ([], [0], [-1], [1], [0, 0], [0, 1], ["x"],
                       [X("QQ[x,y]", "x")], [X("QQ[x,y]", "x+y")])
] + [
    ("PolyRing.__getitem__", [RG("QQ[x,y]"), key], {})
    for key in (0, 1, -1, -2, 2, False, True)
]

CASES += [
    ("PolyRing.to_ground", [RG("QQ[x]")], {}),
]
