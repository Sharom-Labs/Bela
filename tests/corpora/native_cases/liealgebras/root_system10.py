"""Live RootSystem enumeration and addition, including source failures."""

from _native_case_types import OB, ST, T

CASES = [
    ("RootSystem.all_roots", [ST("liealgebras.root_system.RootSystem", T(spec))], {})
    for spec in ("A1", "A3", "B2", "C3", "D4", "E6", "E7", "E8", "F4", "G2", "E5")
]
CASES.extend(
    [
        (
            "RootSystem.add_as_roots",
            [
                ST("liealgebras.root_system.RootSystem", T("A3")),
                [1, 0, -1, 0],
                [0, 0, 1, -1],
            ],
            {},
        ),
        (
            "RootSystem.add_as_roots",
            [
                ST("liealgebras.root_system.RootSystem", T("A3")),
                [1, -1, 0, 0],
                [0, 0, -1, 1],
            ],
            {},
        ),
        (
            "RootSystem.add_as_roots",
            [ST("liealgebras.root_system.RootSystem", T("A3")), [], []],
            {},
        ),
        (
            "RootSystem.add_as_roots",
            [ST("liealgebras.root_system.RootSystem", T("A3")), 1, []],
            {},
        ),
    ]
)

CASES.extend(
    [
        (
            "RootSystem.__new__",
            [
                ST(
                    "_obj_class",
                    ST(
                        "_obj_construct",
                        T("sympy.liealgebras.root_system.RootSystem"),
                        T("A3"),
                    ),
                ),
                T("A3"),
            ],
            {},
        ),
        (
            "RootSystem.__new__",
            [
                ST(
                    "_obj_class",
                    ST(
                        "_obj_construct",
                        T("sympy.liealgebras.root_system.RootSystem"),
                        T("A3"),
                    ),
                ),
                None,
            ],
            {},
        ),
    ]
)


KEY = "sympy.liealgebras.root_system.RootSystem"
LANE_D_CASES = []
for data in ("A3", "B3", "C3", "D4", "E6", "F4", "G2", "E5"):
    LANE_D_CASES.append(("RootSystem.all_roots", [OB(KEY, T(data))], {}))
for x, y in (([1, -1, 0, 0], [0, 1, -1, 0]), ([1, -1, 0, 0], [0, 0, -1, 1]), ([], [])):
    LANE_D_CASES.append(("RootSystem.add_as_roots", [OB(KEY, T("A3")), x, y], {}))
for data in (T("A3"), T("E5"), [T("B"), 3], T("A-1"), None):
    LANE_D_CASES.append(
        ("RootSystem.__new__", [ST("_obj_class", OB(KEY, T("A3"))), data], {})
    )

CASES.extend(LANE_D_CASES)
