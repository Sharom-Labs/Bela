"""Finite-extension expression/unit protocols on generic field owners."""

from _native_case_types import AD, AM, OB, D, E

IDEAL = "sympy.polys.agca.ideals.Ideal"
MODULE_ELEMENT = "sympy.polys.agca.modules.FreeModuleElement"
CASES = []
# A caller-supplied symbolic identity callable returns the exact element;
# its general-object repr is deterministic on both adapters.
parent = OB(IDEAL, D("ZZ"), to_sympy=E("Lambda(x,x)"))
for values in ([1, 2], [0, 0], [E("x"), 3]):
    element = OB(MODULE_ELEMENT, AM(AD("QQ", "x"), 2), values, ext=parent)
    CASES.append(("ExtensionElement.as_expr", [element], {}))
for value in (None, 0, 2, [], [1], E("x")):
    CASES.append(
        (
            "MonogenicFiniteExtension.is_unit",
            [OB(IDEAL, D("ZZ"), is_Field=True), value],
            {},
        )
    )
for value in (0, 1, -1, 2):
    owner = OB(IDEAL, D("ZZ"), is_Field=False, domain=D("ZZ"))
    element = OB(IDEAL, D("ZZ"), is_ground=True, to_ground=E(f"Lambda((),{value})"))
    CASES.append(("MonogenicFiniteExtension.is_unit", [owner, element], {}))
CASES.append(
    (
        "MonogenicFiniteExtension.is_unit",
        [OB(IDEAL, D("ZZ"), is_Field=False), OB(IDEAL, D("ZZ"), is_ground=False)],
        {},
    )
)
CASES.append(("ExtensionElement.as_expr", [None], {}))
