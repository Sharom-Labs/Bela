"""Owned Lie child-state forwarding and iterable Weyl reduction."""

from _native_case_types import ST, T

CASES = [
    (
        "RootSystem." + method,
        [ST("liealgebras.root_system.RootSystem", T(specification))],
        {},
    )
    for method in ("cartan_matrix", "dynkin_diagram")
    for specification in ("A1", "A3", "B3", "D4", "E6", "F4", "G2", "E5")
]
CASES.extend(
    (
        "WeylGroup.delete_doubles",
        [receiver, T(data) if isinstance(data, str) else data],
        {},
    )
    for receiver in (None, ST("liealgebras.weyl_group.WeylGroup", T("G2")))
    for data in (
        "",
        "a",
        "aa",
        "aabb",
        "aabbaa",
        "abbacddc",
        [1, 1, 2, 2],
        [True, 1],
        [1.0, 1],
        [1, 2, 2, 3, 3],
    )
)
