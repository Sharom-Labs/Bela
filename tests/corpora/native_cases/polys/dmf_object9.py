"""Dense fractions on the general object model: real Python and C results."""

from _native_case_types import OB, ST, D, K

F = OB("sympy.polys.polyclasses.DMF", ([1, 0], [1, 1]), D("ZZ"))
G = OB("sympy.polys.polyclasses.DMF", ([1], [1]), D("ZZ"))
CLS = ST("_obj_class", F)
P = ST("DMP.new", K("DMP"), [1, 0], D("ZZ"), 0)
CASES = [
    ("DMF.new", [CLS, ([1, 0], [1, 1]), D("ZZ"), 0], {}),
    ("DMF.zero", [CLS, 0, D("ZZ")], {}),
    ("DMF.one", [CLS, 0, D("ZZ")], {}),
    ("DMF._parse", [CLS, ([1, 0], [1, 1]), D("ZZ"), 0], {}),
    ("DMF.__init__", [F, [2, 1], D("ZZ")], {}),
    ("DMF.ground_new", [F, 3], {}),
    ("DMF.half_per", [F, [2, 1]], {}),
    ("DMF.per", [F, [2, 1], [1, 1]], {}),
    ("DMF.per", [F, 2, 3], {"kill": True}),
    ("DMF.half_per", [F, 2], {"kill": True}),
    ("DMF.add_ground", [F, 2], {}),
    ("DMF.pow", [F, -2], {}),
    ("DMF.poly_unify", [F, P], {}),
    ("DMF.frac_unify", [F, G], {}),
]
for name in ["add", "sub", "mul", "quo", "exquo"]:
    CASES.append((f"DMF.{name}", [F, G], {}))
    CASES.append((f"DMF.{name}", [F, P], {}))
for name in ["numer", "denom", "cancel", "neg", "invert", "__repr__", "__bool__"]:
    CASES.append((f"DMF.{name}", [F], {}))
for name in [
    "__eq__",
    "__ne__",
    "__lt__",
    "__le__",
    "__gt__",
    "__ge__",
    "__radd__",
    "__rsub__",
    "__rmul__",
    "__truediv__",
    "__rtruediv__",
]:
    CASES.append((f"DMF.{name}", [F, G], {}))

# Domain hashes are runtime-local. A legal direct slot write supplies a
# portable hash input while also exercising live slotted state in C.
CASES.append(
    (
        "DMF.__hash__",
        [OB("sympy.polys.polyclasses.DMF", ([1, 0], [1, 1]), D("ZZ"), dom=0)],
        {},
    )
)
