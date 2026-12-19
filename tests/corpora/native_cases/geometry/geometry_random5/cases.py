"""Exact CPython seeded geometry, not an alternative random backend."""

from _native_case_types import E, T

CASES = []
for op, receiver in [
    ("LinearEntity.random_point", E("Line(Point(0,0),Point(2,1))")),
    ("LinearEntity.random_point", E("Segment(Point(0,0),Point(2,1))")),
    ("Ellipse.random_point", E("Ellipse(Point(0,0),2,1)")),
    ("Plane.random_point", E("Plane(Point3D(0,0,0),normal_vector=(0,0,1))")),
]:
    for seed in [0, 7, True, 0.5, T("bela")]:  # rename-bela: keep legacy key
        CASES.append((op, [receiver], {"seed": seed}))
