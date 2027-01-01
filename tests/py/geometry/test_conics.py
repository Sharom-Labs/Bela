"""``Ellipse``, ``Circle`` and ``Parabola`` against SymPy: construction,
properties, equations, intersections, tangents and normals, and the
transformations."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from geometry_compare import run

CASES = [
    # construction
    "Ellipse((1, 2), 3, 1)",
    "Ellipse((1, 2), 3, 3)",
    "Ellipse((1, 1), 0, 0)",
    "Ellipse((1, 1), 1, 0)",
    "Ellipse(None, 1, 1)",
    "Ellipse((0, 0), hradius=3, eccentricity=Rational(4, 5))",
    "Ellipse((0, 0), vradius=3, eccentricity=Rational(4, 5))",
    "Ellipse((0, 0), 3, eccentricity=-1)",
    "Ellipse(None, None, None, 1)",
    "Ellipse((0, 0, 0), 1, 2)",
    "Circle((0, 0), 5)",
    "Circle((0, 0), 0)",
    "Circle(Point(0, 0), Point(3, 0), Point(0, 4))",
    "Circle(Point(0, 0), Point(1, 1), Point(2, 2))",
    "Circle(Point(0, 0))",
    "Circle((0, 0), 2*I)",
    "Circle(x**2 + y**2 + 3*x + 4*y - 8)",
    "Circle(6*x**2 + 6*y**2 + 6*x + 8*y - 25)",
    "Circle(a**2 + b**2 - 25, x='a', y='b')",
    "Circle(x**2 + 6*y + 8)",
    "Circle((0, 0), 0.5)",
    "Circle((0, 0), 0.5, evaluate=False)",
    # properties
    "Ellipse((0, 0), 4, 2).foci",
    "Ellipse((0, 0), 2, 4).foci",
    "Ellipse((0, 0), 4, 2).eccentricity",
    "Ellipse((0, 0), 4, 2).focus_distance",
    "Ellipse((0, 0), 4, 2).apoapsis",
    "Ellipse((0, 0), 4, 2).periapsis",
    "Ellipse((0, 0), 4, 2).semilatus_rectum",
    "Ellipse((0, 0), 4, 2).circumference",
    "Ellipse((0, 0), a, b).major",
    "Ellipse((0, 0), k, k + 1).minor",
    "Ellipse((0, 0), 4, 2).area",
    "Ellipse((x, y), 4, 2).bounds",
    "Circle((1, 1), a).vradius",
    "Circle((1, 1), 5).circumference",
    "Ellipse((1, 2), 3, 1).equation()",
    "Ellipse((1, 0), 3, 2).equation(_slope=1)",
    "Circle((1, 2), 3).equation('a', 'b')",
    "Ellipse((1, 2), 3, 1).evolute()",
    "Circle((1, 2), 3).evolute()",
    "Ellipse((1, 2), 3, 1).arbitrary_point()",
    "Ellipse((1, 2), 3, 1).plot_interval()",
    "Ellipse((1, 2), 3, 1).auxiliary_circle()",
    "Ellipse((1, 2), 3, 1).director_circle()",
    "Ellipse((0, 0), 5, 4).second_moment_of_area()",
    "Ellipse((0, 0), 5, 4).second_moment_of_area(Point(6, 5))",
    "Ellipse((0, 0), 5, 4).polar_second_moment_of_area()",
    "Ellipse((0, 0), 5, 4).section_modulus()",
    "Ellipse((0, 0), 5, 4).section_modulus((1, 2))",
    "Ellipse((1, 0), 3, 2)._svg(2, '#FFAAFF')",
    # relations
    "Point(0, 1) in Circle((0, 0), 1)",
    "Point(1, 1) in Circle((0, 0), 1)",
    "Circle((0, 0), 1).encloses_point((0.5, 0.5))",
    "Ellipse((0, 0), 4, 2).encloses_point((5, 0))",
    "Circle((0, 0), 5).encloses(Segment((0, 0), (1, 1)))",
    "Circle((0, 0), 5).encloses(Circle((0, 0), 4))",
    "Circle((0, 0), 5).encloses(RegularPolygon((8, 8), 1, 3))",
    # intersections and tangents
    "Circle((0, 0), 1).intersection(Line((0, 0), (1, 1)))",
    "Circle((0, 0), 1).intersection(Circle((1, 0), 1))",
    "Circle((0, 0), 1).intersection(Circle((0, 0), 1))",
    "Ellipse((0, 0), 2, 1).intersection(Segment((0, 0), (3, 0)))",
    "Ellipse((0, 0), 2, 1).intersection(Ray((0, 0), (0, 3)))",
    "Ellipse((0, 0), 2, 1).intersection(Ellipse((0, 0), 1, 2))",
    "Ellipse((0, 0), 2, 1).intersection(Point(2, 0))",
    "Circle((0, 0), 1).intersection(Line3D((0, 0, 0), (1, 1, 1)))",
    "Circle((0, 0), 1).is_tangent(Line((1, 0), (1, 1)))",
    "Circle((0, 0), 1).is_tangent(Circle((2, 0), 1))",
    "Circle((0, 0), 1).is_tangent(Segment((1, -1), (1, 1)))",
    "Circle((0, 0), 1).tangent_lines((1, 0))",
    "Circle((0, 0), 1).tangent_lines((2, 0))",
    "Ellipse((0, 0), 2, 1).tangent_lines((3, 3))",
    "Ellipse((0, 0), 2, 1).tangent_lines((0, 0))",
    "Ellipse((0, 0), 3, 2).normal_lines((3, 0))",
    "Circle((0, 0), 5).parameter_value((3, 4), t)",
    # transformations
    "Circle((1, 1), 2).scale(2, 3)",
    "Circle((1, 1), 2).scale(2, 2, (1, 0))",
    "Ellipse((1, 1), 3, 2).scale(2, 3)",
    "Ellipse((1, 1), 3, 2).rotate(pi/2)",
    "Ellipse((1, 1), 3, 2).rotate(pi)",
    "Ellipse((1, 1), 3, 2).rotate(pi/3)",
    "Circle((1, 1), 2).rotate(pi/3, (1, 0))",
    "Circle((1, 1), 2).translate(2, 3)",
    "Circle((1, 2), 3).reflect(Line((0, 1), slope=1))",
    "Ellipse((1, 2), 3, 1).reflect(Line((0, 0), (1, 0)))",
    "Ellipse((1, 2), 3, 1).reflect(Line((0, 1), slope=1))",
    "Ellipse((pi, pi), pi, -pi).n(2)",
    "Circle((x, 2), 3).subs(x, 1)",
    # parabolas
    "Parabola((0, 0), Line((5, 8), (7, 8)))",
    "Parabola((5, 8), Line((5, 8), (7, 8)))",
    "Parabola((3, 7), Line((0, -2), (5, -2))).equation()",
    "Parabola((3, 7), Line((-2, 0), (-2, 5))).equation()",
    "Parabola((0, 0), Line((1, 4), (5, 2))).equation()",
    "Parabola((3, 7), Line((0, -2), (5, -2))).vertex",
    "Parabola((0, 0), Line((1, 4), (5, 2))).vertex",
    "Parabola((3, 7), Line((0, -2), (5, -2))).focal_length",
    "Parabola((3, 7), Line((0, -2), (5, -2))).p_parameter",
    "Parabola((3, 7), Line((0, -2), (5, -2))).axis_of_symmetry",
    "Parabola((3, 7), Line((0, -2), (5, -2))).eccentricity",
    "Parabola((0, 0), Line((-3, -3), (3, -3))).intersection(Line((-3, 0), (3, 0)))",
    "Parabola((0, 0), Line((-3, -3), (3, -3))).intersection(Segment((-3, 0), (0, 0)))",
    "Parabola((0, 0), Line((-3, -3), (3, -3))).intersection(Circle((0, 0), 3))",
    "Parabola((0, 0), Line((-3, -3), (3, -3))).intersection(Point(0, -3/2))",
    "Parabola((0, 0), Line((-3, -3), (3, -3))).intersection(Line3D((0, 0, 0), (1, 1, 1)))",
]


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


def test_evolute_of_a_tall_ellipse_has_its_cusps():
    x, y = sympy_bela.symbols("x y", real=True)
    evolute = sympy_bela.Ellipse((0, 0), 2, 3).evolute(x, y)
    # The center of curvature at a vertex: (a**2 - b**2)/a, and the same for b.
    for cusp in ((sympy_bela.Rational(5, 2), 0), (0, sympy_bela.Rational(5, 3))):
        assert evolute.subs({x: cusp[0], y: cusp[1]}) == 0
