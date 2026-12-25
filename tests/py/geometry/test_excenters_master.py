"""Master #28262: excenters divide the full opposite-side weighted sum."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.geometry import Line, Point, Triangle


@pytest.mark.parametrize(
    "vertices",
    [
        ((0, 0), (6, 0), (0, 2)),
        ((2, 3), (8, 3), (2, 5)),
        ((0, 0), (3, 0), (0, 4)),
        ((0, 2), (6, 0), (0, 0)),
    ],
)
def test_excenters_are_equidistant_to_supporting_lines(vertices):
    triangle = Triangle(*(Point(*v) for v in vertices))
    assert len(triangle.excenters) == 3
    for center in triangle.excenters.values():
        distances = [
            S.simplify(Line(side.p1, side.p2).distance(center))
            for side in triangle.sides
        ]
        assert distances[0] != 0
        assert S.simplify(distances[0] - distances[1]) == 0
        assert S.simplify(distances[0] - distances[2]) == 0


def test_exact_master_excenters_and_side_keys():
    triangle = Triangle(Point(0, 0), Point(6, 0), Point(0, 2))
    expected = [
        Point(4 + S.sqrt(10), 4 + S.sqrt(10)),
        Point(2 - S.sqrt(10), S.sqrt(10) - 2),
        Point(2 + S.sqrt(10), -S.sqrt(10) - 2),
    ]
    # Vertex i is opposite side i + 1, which its excircle touches.
    assert [triangle.excenters[triangle.sides[i]] for i in (1, 2, 0)] == expected
