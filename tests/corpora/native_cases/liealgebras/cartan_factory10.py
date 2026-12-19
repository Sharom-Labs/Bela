"""The state-free factory's source inputs, errors and arbitrary-precision rank."""

from _native_case_types import OB, ST, E, T


def text(value):
    if isinstance(value, str):
        return T(value)
    if isinstance(value, (tuple, list)):
        return type(value)(text(item) for item in value)
    return value


factory = ST("_obj_construct", T("sympy.liealgebras.cartan_type.CartanType_generator"))

CASES = [
    ("CartanType_generator.__call__", [factory, text(value)], {})
    for value in (
        "A3",
        "B2",
        "C3",
        "D4",
        "E6",
        "E5",
        "F4",
        "G2",
        "H3",
        ["A", 3],
        ["A", 10**100],
        "A0",
        "A-1",
        "",
        "A",
        [],
        ["A"],
        ("A", 3),
        None,
        ["A", "invalid"],
    )
]
CASES.extend(
    [
        ("CartanType_generator.__call__", [factory], {}),
        ("CartanType_generator.__call__", [factory, T("A3"), T("unused")], {}),
    ]
)


KEY = "sympy.liealgebras.cartan_type.CartanType_generator"
LANE_D_CASES = [
    ("CartanType_generator.__call__", [OB(KEY), *args], {})
    for args in [
        [T("A3")],
        [[T("B"), 2]],
        [[T("C"), 3.9]],
        [T("D4")],
        [T("E6")],
        [T("E8")],
        [T("F4")],
        [T("G2")],
        [T("E5")],
        [T("F3")],
        [T("G3")],
        [T("Z3")],
        [T("a3")],
        [T("A-1")],
        [[T("Z"), -1]],
        [T("A0")],
        [T("B0")],
        [T("")],
        [[]],
        [[T("A")]],
        [None],
        [(T("A"), 2)],
        [T("A1__0")],
        [T("A  +3")],
        [T("A3"), T("ignored")],
        [],
        [[T("A"), E("pi")]],
        [[T("B"), None]],
    ]
]
LANE_D_CASES.append(("CartanType_generator.__call__", [None, T("A2")], {}))

CASES.extend(LANE_D_CASES)
