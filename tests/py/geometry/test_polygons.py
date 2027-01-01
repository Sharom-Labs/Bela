"""``Polygon``, ``RegularPolygon`` and ``Triangle`` against SymPy:
construction (with the reduction of repeated and collinear vertices),
equality, areas and moments, angles, containment, intersections, cuts,
distances, the triangle centers and the transformations."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from geometry_compare import run
from sympy_bela import _sympy_bela
from sympy_bela.sympy.geometry import Point, Polygon, Segment

SQ = "Polygon((0, 0), (1, 0), (1, 1), (0, 1))"
P = "Polygon((0, 0), (4, 0), (4, 2), (2, 1), (0, 2))"
T = "Triangle((0, 0), (5, 0), (0, 5))"
CASES = [
    # construction
    SQ,
    "Polygon((0, 0), (1, 0), (2, 0), (2, 2), (0, 2))",
    "Polygon((0, 0), (1, 0), (1, 1), (0, 0))",
    "Polygon((0, 0), (1, 0), (1, 0), (0, 1))",
    "Polygon((0, 0), (1, 1), (2, 2))",
    "Polygon((0, 0), (1, 1))",
    "Polygon((0, 0))",
    "Polygon((0, 0), 1, n=4)",
    "Polygon((0, 0), 1, pi/4, n=5)",
    "Polygon((0, 0, 0), (1, 0), (1, 1))",
    "Triangle((0, 0), (1, 1), (2, 2))",
    "Triangle((0, 0), (1, 0), (0, 0))",
    "Triangle(sss=(3, 4, 5))",
    "Triangle(sss=(1, 2, 5))",
    "Triangle(asa=(30, 1, 30))",
    "Triangle(sas=(1, 45, 2))",
    "Triangle((0, 0), (1, 0))",
    "RegularPolygon((0, 0), 1, 5)",
    "RegularPolygon((0, 0), 1, 5, 7)",
    "RegularPolygon((0, 0), 1, 2)",
    "RegularPolygon((0, 0), 1, 2.5)",
    "RegularPolygon((0, 0), Point(0, 1), 3)",
    # equality and hashing
    f"{SQ} == Polygon((1, 0), (1, 1), (0, 1), (0, 0))",
    f"{SQ} == Polygon((0, 1), (1, 1), (1, 0), (0, 0))",
    f"hash({SQ}) == hash(Polygon((1, 0), (1, 1), (0, 1), (0, 0)))",
    f"{T} == Triangle((5, 0), (0, 5), (0, 0))",
    "RegularPolygon((0, 0), 1, 3) == RegularPolygon((0, 0), 1, 3, 0)",
    "RegularPolygon((0, 0), 1, 4) == Polygon((1, 0), (0, 1), (-1, 0), (0, -1))",
    # properties
    f"{P}.area",
    f"{P}.perimeter",
    f"{P}.centroid",
    f"{P}.vertices",
    f"{P}.sides",
    f"{P}.bounds",
    f"{P}.angles",
    f"{P}.is_convex()",
    f"{SQ}.is_convex()",
    f"{P}.second_moment_of_area()",
    f"{P}.second_moment_of_area((1, 1))",
    f"{P}.polar_second_moment_of_area()",
    f"{P}.first_moment_of_area()",
    f"{SQ}.first_moment_of_area((0, 0))",
    f"{P}.section_modulus()",
    f"{P}.arbitrary_point()",
    f"{SQ}.plot_interval()",
    f"{SQ}.parameter_value((1, 1/2), t)",
    f"{SQ}.bisectors()",
    f"{SQ}.bisectors(prec=3)",
    f"{SQ}._svg()",
    "Polygon((0, 0), (x, 0), (x, y), (0, y)).area",
    # containment and intersections
    f"Point(1, 1) in {P}",
    f"Point(2, 1) in {P}",
    f"Segment((0, 0), (1, 0)) in {P}",
    f"{P}.encloses_point((1, 1))",
    f"{P}.encloses_point((3, 1.9))",
    f"{P}.encloses_point((x, 1))",
    f"{SQ}.encloses_point((1/2, 1/2))",
    "RegularPolygon((0, 0), 1, 6).encloses_point((0.9, 0))",
    f"{P}.intersection(Line((0, 1), (1, 1)))",
    f"{P}.intersection({SQ})",
    f"{SQ}.intersection(Circle((0, 0), 1))",
    f"{P}.cut_section(Line((0, 1), slope=0))",
    f"{SQ}.cut_section(Line((0, 3), slope=0))",
    f"{P}.distance(Point(5, 1))",
    f"{SQ}.distance(Polygon((2, 2), (3, 2), (3, 3)))",
    f"{SQ}.distance({P})",
    # regular polygons
    "RegularPolygon((0, 0), 1, 5).vertices",
    "RegularPolygon((0, 0), 2, 6).area",
    "RegularPolygon((0, 0), 2, 6).length",
    "RegularPolygon((0, 0), 2, 6).apothem",
    "RegularPolygon((0, 0), 2, 6).interior_angle",
    "RegularPolygon((0, 0), 2, 6).exterior_angle",
    "RegularPolygon((0, 0), 2, 6).circumcircle",
    "RegularPolygon((0, 0), 2, 6).incircle",
    "RegularPolygon((0, 0), 2, 6).angles",
    "RegularPolygon((0, 0), 2, 6).rotation",
    "RegularPolygon((0, 0), 2, 6).rotate(pi/7)",
    "RegularPolygon((0, 0), 2, 6).scale(2, 2)",
    "RegularPolygon((0, 0), 2, 6).scale(2, 3)",
    "RegularPolygon((1, 2), 1, 5).reflect(Line((0, pi), slope=sqrt(2)))",
    "RegularPolygon((0, pi), pi, 4, pi).n(2)",
    # triangles
    f"{T}.altitudes",
    f"{T}.orthocenter",
    f"{T}.circumcenter",
    f"{T}.circumradius",
    f"{T}.circumcircle",
    f"{T}.incenter",
    f"{T}.inradius",
    f"{T}.incircle",
    f"{T}.exradii",
    f"{T}.excenters",
    f"{T}.medians",
    f"{T}.medial",
    f"{T}.nine_point_circle",
    f"{T}.eulerline",
    f"{T}.bisectors()",
    f"{T}.is_right()",
    f"{T}.is_isosceles()",
    f"{T}.is_scalene()",
    f"{T}.is_equilateral()",
    f"{T}.is_similar(Triangle((0, 0), (10, 0), (0, 10)))",
    "Triangle((0, 0), (6, 0), (3, sqrt(27))).eulerline",
    "Triangle((0, 0), (x, 0), (0, x)).inradius",
    # transformations
    f"{T}.rotate(pi/2)",
    f"{T}.scale(2)",
    f"{T}.translate(2, 2)",
    f"{T}.reflect(Line((0, 1), slope=1))",
    f"{P}.subs(Point(4, 2), Point(5, 3))",
]


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    if src == f"{P}.subs(Point(4, 2), Point(5, 3))":
        # #29044: retain the old recursion outcome and the complete literal
        # master polygon; point substitution now descends structurally.
        assert run(sympy, src) == ("ERR RecursionError", 0)
        adopted = "Polygon((0, 0), (4, 0), (5, 3), (2, 1), (0, 2))"
        assert run(sympy_bela, src) == run(sympy, adopted)
        return
    if src == f"{T}.excenters":
        # #28262: pin both the retained 1.14 baseline and reviewed master
        # result; all dictionary keys, coordinates and warnings still compare.
        legacy = "[Point(25*sqrt(2), 5*sqrt(2)/2), Point(-25*sqrt(2), 5 + 5*sqrt(2)/2), Point(25*sqrt(2), -5*sqrt(2)/2)]"
        # (Each center is listed at the side that its circle touches.)
        adopted = "[Point(5*sqrt(2)/2, -5*sqrt(2)/2), Point(5 + 5*sqrt(2)/2, 5 + 5*sqrt(2)/2), Point(-5*sqrt(2)/2, 5*sqrt(2)/2)]"
        assert run(sympy, src) == run(sympy, f"dict(zip({T}.sides, {legacy}))")
        assert run(sympy_bela, src) == run(sympy, f"dict(zip({T}.sides, {adopted}))")
        return
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("swap_axes", [False, True])
def test_distance_of_disjoint_convex_polygons_uses_closest_edge(swap_axes):
    a = [(0, 0), (3, 0), (4, 1)]
    b = [(9, -1), (12, 7), (14, 1)]
    if swap_axes:
        a, b = [(y, x) for x, y in a], [(y, x) for x, y in b]
    p, q = Polygon(*a), Polygon(*b)
    # In the original coordinates, parallel supporting lines of normal
    # (8, -3) have separation 46/sqrt(73). The orthogonal projection
    # of (4, 1) onto the other line lies on the segment, attaining it.
    distance = p.distance(q)
    assert distance > 0 and distance**2 == sympy_bela.Rational(2116, 73)
    assert q.distance(p) == distance


def test_spin():
    for M in (sympy_bela, sympy):
        p = M.RegularPolygon(M.Point(0, 0), 1, 3, 0)
        p.spin(M.pi / 2)
        assert str(p.vertices[0]) == "Point2D(0, 1)"
        assert str(p) == "RegularPolygon(Point2D(0, 0), 1, 3, pi/2)"


def test_symbolic_spin_free_symbols_uses_current_state():
    for M in (sympy, sympy_bela):
        a = M.Symbol("a")
        polygon = M.RegularPolygon(M.Point(0, 0), 1, 4)
        copy = polygon.copy()
        assert polygon.spin(a) is None
        assert polygon.free_symbols == {a}
        assert copy.free_symbols == set()
        polygon.spin(-a)
        assert polygon.free_symbols == set()


@pytest.mark.parametrize(
    "entity", [Segment((1, 3), (5, 3)), Polygon((1, 3), (5, 3), (1, 4))]
)
def test_endpoints_inside_do_not_certify_enclosure(entity):
    outer = Polygon((0, 0), (6, 0), (6, 6), (4, 6), (4, 2), (2, 2), (2, 6), (0, 6))
    assert outer.encloses_point(Point(1, 3))
    assert outer.encloses_point(Point(5, 3))
    assert not outer.encloses_point(Point(3, 3))
    assert not outer.encloses(entity)
    assert outer.encloses(Segment((1, 3), (1, 4)))


@pytest.mark.parametrize("as_c", [False, True])
def test_repeated_rotation_preserves_identity_and_updates_geometry(as_c):
    outputs = []
    for lib in (sympy, sympy_bela):
        p = lib.RegularPolygon(lib.Point(1, 2), 3, 5, lib.pi / 3)
        alias = p
        for angle in (lib.pi / 6, 4 * lib.pi, -lib.pi / 2):
            if lib is sympy_bela and as_c:
                result = _sympy_bela._native_call_as_c("RegularPolygon.spin", (p, angle), {})
            else:
                result = p.spin(angle)
            assert result is None and p is alias
        outputs.append((str(p.rotation), tuple(map(str, p.args)), str(p.vertices[0])))
    assert outputs[0] == outputs[1]


def test_failed_spin_does_not_mutate_receiver():
    p = sympy_bela.RegularPolygon(sympy_bela.Point(0, 0), 1, 3)
    before = p.args
    with pytest.raises(TypeError):
        p.spin(None)
    assert p.args == before


@pytest.mark.parametrize("as_c", [False, True])
@pytest.mark.parametrize(
    "method, args",
    [
        ("rotate", ("pi/3",)),
        ("scale", (2, 2)),
        ("encloses_point", ((0, 0),)),
        ("reflect", ("Line(Point(0,0),Point(1,0))",)),
    ],
)
def test_transform_preserves_input(as_c, method, args):
    results = []
    for lib in (sympy, sympy_bela):
        polygon = lib.RegularPolygon(lib.Point(0, 0), 2, 4)
        before = polygon.args
        args_lib = tuple(
            lib.sympify(arg) if isinstance(arg, str) else arg for arg in args
        )
        result = (
            _sympy_bela._native_call_as_c(
                "RegularPolygon." + method, (polygon, *args_lib), {}
            )
            if lib is sympy_bela and as_c
            else getattr(polygon, method)(*args_lib)
        )
        assert polygon.args == before
        results.append(str(result))
    assert results[0] == results[1]


@pytest.mark.parametrize("as_c", [False, True])
@pytest.mark.parametrize("line", [None, 2])
def test_invalid_reflection_errors(as_c, line):
    polygon = sympy_bela.RegularPolygon(sympy_bela.Point(0, 0), 2, 4)
    if as_c:
        with pytest.raises(_sympy_bela.NativeCallError) as error:
            _sympy_bela._native_call_as_c("RegularPolygon.reflect", (polygon, line), {})
        assert error.value.args == (
            "AttributeError",
            f"'{type(line).__name__}' object has no attribute 'slope'",
        )
    else:
        with pytest.raises(AttributeError, match="has no attribute 'slope'"):
            polygon.reflect(line)


@pytest.mark.parametrize(
    "method, args",
    [
        ("rotate", ("pi/3",)),
        ("scale", (2, 2)),
        ("encloses_point", ((0, 0),)),
        ("reflect", ("Line(Point(0,0),Point(1,0))",)),
    ],
)
def test_current_spun_view(method, args):
    results = []
    for lib in (sympy, sympy_bela):
        polygon = lib.RegularPolygon(lib.Point(0, 0), 2, 4)
        assert polygon.spin(lib.pi / 8) is None
        args_lib = tuple(
            lib.sympify(arg) if isinstance(arg, str) else arg for arg in args
        )
        results.append(str(getattr(polygon, method)(*args_lib)))
    assert results[0] == results[1]


def test_second_moments_do_not_depend_on_the_order_of_the_corners():
    corners = [(0, 0), (2, 0), (2, 1), (0, 1)]
    # width*height**3/12 and height*width**3/12
    expected = (sympy_bela.Rational(1, 6), sympy_bela.Rational(2, 3), 0)
    for order in (corners, corners[::-1]):
        p = Polygon(*order)
        assert p.second_moment_of_area() == expected
        assert p.polar_second_moment_of_area() == sympy_bela.Rational(5, 6)
        # About the corner at the origin: width*height**3/3, and so on.
        assert p.second_moment_of_area(Point(0, 0)) == (
            sympy_bela.Rational(2, 3),
            sympy_bela.Rational(8, 3),
            1,
        )
