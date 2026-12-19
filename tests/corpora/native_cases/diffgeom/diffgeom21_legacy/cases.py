"""Deprecated connections: mutable genuine owners, forward/inverse and failure paths."""

from _native_case_types import E, M

from ..diffgeom21_transform.cases import _systems

CASES = []
for inverse in (False, True):
    for gaps in (False, True):
        c, d = _systems()
        CASES.append(
            (
                "CoordSystem.connect_to",
                [c, d, [E("x"), E("y")], [E("2*x+y"), E("x-y")], inverse, gaps],
                {},
            )
        )
for source, target in ((0, 0), (0, 1)):
    c = _systems()
    for coords in ([2, 3], [], M("((2,3),)")):
        CASES.append(
            ("CoordSystem.coord_tuple_transform_to", [c[source], c[target], coords], {})
        )
c, d = _systems()
c.fields["transforms"] = {d: (M("((x,),(y,))"), M("((2*x+y,),(x-y,))"))}
for coords in ([2, 3], [E("a"), E("b")], [7], [2, 3, 4]):
    CASES.append(("CoordSystem.coord_tuple_transform_to", [c, d, coords], {}))
