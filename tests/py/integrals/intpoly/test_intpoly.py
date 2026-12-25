"""``sympy.integrals.intpoly`` computes with the Python values given (an
``int`` divided by an ``int`` is a ``float``, dict keys keep their types and
order) and its results match SymPy's exactly, errors included."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_display import assert_relational_display


def show(M, v):
    """A comparable form of a result: types, values and orders."""
    if isinstance(v, M.Basic):
        return ("S", M.srepr(v))
    if isinstance(v, bool) or v is None:
        return v
    if isinstance(v, int):
        return ("int", v)
    if isinstance(v, float):
        return ("float", repr(v))
    if isinstance(v, (set, frozenset)):
        return ("set", sorted(map(repr, (show(M, i) for i in v))))
    if isinstance(v, dict):
        return ("dict", [(show(M, k), show(M, w)) for k, w in v.items()])
    if isinstance(v, (list, tuple)):
        return (type(v).__name__, [show(M, i) for i in v])
    return ("?", type(v).__name__)


CUBE = (
    "[[(0, 0, 0), (0, 0, 5), (0, 5, 0), (0, 5, 5), (5, 0, 0), (5, 0, 5),"
    " (5, 5, 0), (5, 5, 5)], [2, 6, 7, 3], [3, 7, 5, 1], [7, 6, 4, 5],"
    " [1, 5, 4, 0], [3, 1, 0, 2], [0, 4, 6, 2]]"
)
TRI = "Polygon(Point(0, 3), Point(5, 3), Point(1, 1))"
SQUARE = "Polygon(Point(0, 0), Point(0, 1), Point(1, 1), Point(1, 0))"

AFFINE_TETRAHEDRON = (
    "polytope_integrate([[(0, 0, 0), (1.5, 0, 0), (0, 1.25, 0), (0, 0, 2)],"
    " [0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]], x + 1)"
)

CASES = [
    # decompose: Python int or SymPy Integer keys, in the order of the terms
    "decompose(x**2 + y)",
    "decompose(8*x**2 + 4*y + 7)",
    "decompose(x**3*y**2)",
    "decompose(3)",
    "decompose(x**2 + 3*y*x, True)",
    # best_origin: int / int is a float
    "best_origin((2, 0), 3, Segment2D(Point(S(3)/2, 0), Point(S(3)/2, 3)), x**7)",
    "best_origin((0, 2), 3, Segment2D(Point(0, S(3)/2), Point(3, S(3)/2)), x**7)",
    "best_origin((1, 1), 2, Segment2D(Point(0, 2), Point(2, 0)), x**3*y**7)",
    "best_origin((2, 1), 3, Segment2D(Point(0, 3), Point(1, 1)), x**2 + y + z)",
    "best_origin((2, 1), 3, Segment2D(Point(0, 3), Point(1, 1)), z)",
    "best_origin((2, 1), 3, Segment2D(Point(0, 3), Point(1, 1)), 5)",
    # hyperplanes
    f"hyperplane_parameters({TRI})",
    f"hyperplane_parameters({CUBE}[1:], {CUBE}[0])",
    "hyperplane_parameters([[0, 1, 2]], [(0, 0, 0), (1, 1, 1), (2, 2, 2)])",
    "hyperplane_parameters([[0, 1, 2]], [(0, 0, 0), (1.5, 0, 0), (0, 2, 0.5)])",
    (
        "hyperplane_parameters(Polygon(Point(0, 0), Point(0, sqrt(3)),"
        " Point(sqrt(3), sqrt(3)), Point(sqrt(3), 0)))"
    ),
    # small helpers
    "gradient_terms(2)",
    "gradient_terms(2, 3)",
    "norm(Point(2, 7))",
    "norm((1, 2.5, 3))",
    "norm(Point(1, 2, 3))",
    "norm({1: 3, 2: 4})",
    "norm(5)",
    (
        "intersection(Segment2D(Point(1, 1), Point(3, 5)),"
        " Segment2D(Point(2, 0), Point(2, 5)), 'segment2D')"
    ),
    "intersection(((-1, 0), 0), ((0, 1), 1), 'plane2D')",
    "intersection(((1, 0), 0), ((2, 0), 1), 'plane2D')",
    "intersection(((1, 0), 0), ((2, 0), 1), 'planeXY')",
    "[is_vertex(e) for e in (2, (2, 3), [2, 3], Point(2, 3), (2, 3, 4), (1, 2, 3, 4))]",
    "cross_product((0, 0, 0), (1, 2, 3), (4.5, 5, 6))",
    "lineseg_integrate(None, 0, [(0, 5, 0), (5, 5, 0)], x*y + z, 2)",
    "lineseg_integrate(None, 0, [(0, 0.5, 0), (5, 5, 0)], x*y, 2)",
    "point_sort([Point(0, 0), Point(1, 0), Point(1, 1)])",
    "point_sort([Point(0, 0), Point(1, 0), Point(1, 1), Point(0, 1)], clockwise=False)",
    "point_sort([Point(0, 0, 0), Point(1, 0, 0), Point(1, 1, 0)], normal=(0, 0, 1))",
    "point_sort([Point(0, 0, 0), Point(1, 1, 1), Point(2, 2, 2)], normal=(0, 0, 1))",
    "point_sort([Point(3, 4)])",
    "strip(3*x*y)",
    "strip(S(5))",
    # integration
    f"polytope_integrate({TRI}, 6*x**2 - 40*y)",
    f"polytope_integrate({TRI}, x**2 + y**2, clockwise=True)",
    f"polytope_integrate({SQUARE}, max_degree=3)",
    f"polytope_integrate({SQUARE}, [1, x, y, x*y, 3 + x**2*y, x + x*y**2])",
    f"polytope_integrate({SQUARE}, [0, 1, x, x*y**2, x*y**3, 2*x + 3], max_degree=3)",
    "polytope_integrate([((-1, 0), 0), ((1, 2), 4), ((0, -1), 0)], x*y)",
    "polytope_integrate([((-1, 0), 0), ((1, 2), 4), ((0, -1), 0)], x, max_degree=2)",
    (
        "polytope_integrate([((-1, 0), 0), ((0, sqrt(3)), 3), ((sqrt(3), 0), 3),"
        " ((0, -1), 0)], x + y)"
    ),
    (
        "polytope_integrate(Polygon(Point(1.220, -0.827), Point(-1.490, -4.503),"
        " Point(-3.766, -1.622), Point(-4.240, -0.091)), x**2 + x*y + y**2)"
    ),
    f"polytope_integrate({CUBE}, x**2 + y*z)",
    f"polytope_integrate({CUBE}, [x**2, y*z], max_degree=2)",
    f"polytope_integrate({CUBE}, max_degree=2)",
    (
        "polytope_integrate([[(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1),"
        " (S.One/4, S.One/4, S.One/4)], [0, 2, 1], [1, 3, 0], [4, 2, 3], [4, 3, 1],"
        " [0, 1, 2], [2, 4, 1], [0, 3, 2]], x**2 + y**2 + x*y + z**2)"
    ),
    AFFINE_TETRAHEDRON,
    f"main_integrate(x**2 + y**2, {TRI}.sides, hyperplane_parameters({TRI}), max_degree=1)",
    (
        f"main_integrate3d(1, {CUBE}[1:], {CUBE}[0],"
        f" hyperplane_parameters({CUBE}[1:], {CUBE}[0]), max_degree=1)"
    ),
    f"integration_reduction({TRI}.sides, 0, (0, 1), 3, x*y, (x, y), 2)",
    f"left_integral2D(3, 0, {TRI}.sides, {TRI}.sides[0].points[0], x + 1, (x, y))",
    f"left_integral3D({CUBE}[1:], 3, x, {CUBE}[0], ([0, -1, 0], -5), 1)",
    # errors
    f"polytope_integrate({TRI})",
    f"polytope_integrate({CUBE}, 1, clockwise=True)",
    "polytope_integrate([((-1, 0), 0), ((1, 2), 4), ((0, -1), 0)], [x], max_degree=2)",
    "polytope_integrate([((0, 0, 1), 0), ((1, 0, 0), 4)], x)",
    (
        f"integration_reduction_dynamic({TRI}.sides, 0, (0, 1), 3, 2, 1, (x, y), 1,"
        f" 0, 1, {TRI}.sides[0].points[0], [], 3)"
    ),
    "best_origin((2, 1), 3, Segment2D(Point(0, 3), Point(1, 1)), x**n + y)",
]


def run(M, source, *, normalized=True):
    ns = public(M)
    ns.update(public(importlib.import_module(f"{M.__name__}.integrals.intpoly")))
    ns["n"] = M.Symbol("n")
    try:
        value = eval(source, ns)
        return show(M, value) if normalized else value
    except NameError:
        raise
    except Exception as error:  # noqa: BLE001 - compare the error
        return ("ERR", type(error).__name__, str(error))


@pytest.mark.parametrize("source", CASES)
def test_intpoly_matches_sympy(source, sympy_reference):
    expected = sympy_reference.expected_value(
        ("test_intpoly_matches_sympy", source),
        lambda: run(sympy, source),
        is_error=lambda v: isinstance(v, tuple) and v[:1] == ("ERR",),
    )
    if source == AFFINE_TETRAHEDRON:
        assert expected == ("S", "nan")
        value = run(sympy_bela, source, normalized=False)
        # Volume * affine function at the centroid = (5/8) * (11/8).
        assert float(value) == pytest.approx(55 / 64, abs=1e-15, rel=0)
    else:
        assert_relational_display(run(sympy_bela, source), expected)
