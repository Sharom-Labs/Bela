"""Fresh point fixtures use native C constructors and source field snapshots."""

from _native_case_types import OB, E

KEY = "sympy.ntheory.ecm.Point"


def point(x=11, z=16, a=7, mod=29):
    return OB(KEY, x, z, a, mod)


CASES = [
    ("Point.__init__", [point(), 3, 4, 5, 7], {}),
    ("Point.__eq__", [point(), point()], {}),
    ("Point.__eq__", [point(), point(a=8)], {}),
    ("Point.__eq__", [point(), None], {}),
    ("Point.add", [point(13, 10), point(), point()], {}),
    ("Point.double", [point()], {}),
    ("Point.double", [point(mod=-29)], {}),
    ("Point.double", [point(mod=0)], {}),
    ("Point.double", [point(x=11.5)], {}),
    (
        "Point.double",
        [point(E("Integer(11)"), E("Integer(16)"), E("Integer(7)"), E("Integer(29)"))],
        {},
    ),
    ("Point.double", [point(mod=None)], {}),
    ("Point.double", [point(mod=E("Integer(29)"))], {}),
    (
        "Point.double",
        [point(E("Integer(11)"), E("Integer(16)"), E("Integer(7)"), None)],
        {},
    ),
    (
        "Point.double",
        [point(E("Integer(11)"), E("Integer(16)"), E("Integer(7)"), E("Float(29)"))],
        {},
    ),
    ("Point.mont_ladder", [point(), 0], {}),
    ("Point.mont_ladder", [point(), 1], {}),
    ("Point.mont_ladder", [point(), 3], {}),
    ("Point.mont_ladder", [point(), -3], {}),
    ("Point.mont_ladder", [point(), 1.5], {}),
]
