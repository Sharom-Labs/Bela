"""SymPy's ``sympy.geometry``: points, lines, rays and segments, ellipses
and circles, polygons, curves, parabolas and planes in Euclidean space. The
entities are native nodes of the Rust core (``bela_geometry``);
these modules hold their Python shells.
"""

from sympy_bela.geometry.curve import Curve
from sympy_bela.geometry.ellipse import Circle, Ellipse
from sympy_bela.geometry.exceptions import GeometryError
from sympy_bela.geometry.line import (
    Line,
    Line2D,
    Line3D,
    Ray,
    Ray2D,
    Ray3D,
    Segment,
    Segment2D,
    Segment3D,
)
from sympy_bela.geometry.parabola import Parabola
from sympy_bela.geometry.plane import Plane
from sympy_bela.geometry.point import Point, Point2D, Point3D
from sympy_bela.geometry.polygon import Polygon, RegularPolygon, Triangle, deg, rad
from sympy_bela.geometry.util import (
    are_similar,
    centroid,
    closest_points,
    convex_hull,
    farthest_points,
    idiff,
    intersection,
)

# fmt: off
__all__ = [
    'Circle',
    'Curve',
    'Ellipse',
    'GeometryError',
    'Line',
    'Line2D',
    'Line3D',
    'Parabola',
    'Plane',
    'Point',
    'Point2D',
    'Point3D',
    'Polygon',
    'Ray',
    'Ray2D',
    'Ray3D',
    'RegularPolygon',
    'Segment',
    'Segment2D',
    'Segment3D',
    'Triangle',
    'are_similar',
    'centroid',
    'closest_points',
    'convex_hull',
    'deg',
    'farthest_points',
    'idiff',
    'intersection',
    'rad',
]
# fmt: on
