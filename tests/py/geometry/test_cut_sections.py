"""Cutting a polygon by a line, a ray, or a segment."""

import pytest
from sympy_bela.sympy import Circle, Line, Point, Polygon, Ray, RegularPolygon, Segment, simplify

SQUARE = Polygon((0, 0), (2, 0), (2, 2), (0, 2))


@pytest.mark.parametrize("polygon", [SQUARE, RegularPolygon((1, 1), 1, 3)])
@pytest.mark.parametrize("kind", [Line, Ray, Segment])
def test_the_parts_make_up_the_polygon(polygon, kind):
    whole = polygon.cut_section(Line((1, 1), (2, 1)))
    parts = polygon.cut_section(kind((1, 1), (2, 1)))
    assert parts == whole
    assert simplify(sum(abs(p.area) for p in parts) - abs(polygon.area)) == 0


def test_only_lines_cut():
    for other in (Point(1, 1), Circle((1, 1), 1), SQUARE):
        with pytest.raises(TypeError):
            SQUARE.cut_section(other)
