"""Integration of polynomials over 2- and 3-polytopes
(``sympy.integrals.intpoly``); the algorithms are in Rust
(``bela_geometry::intpoly``), which computes with the Python values
given (``int``, ``float``, tuples, lists) as SymPy does.

Chin, Eric B., Jean B. Lasserre, and N. Sukumar. "Numerical integration of
homogeneous functions on convex and nonconvex polygons and polyhedra."
Computational Mechanics 56.6 (2015): 967-981.
"""

import sys
from functools import cmp_to_key  # noqa: F401  (SymPy's module namespace)

import sympy_bela._sympy_bela as _r
from sympy_bela.abc import x, y, z  # noqa: F401
from sympy_bela.core import Expr, S, Symbol, diff  # noqa: F401
from sympy_bela.core.sympify import _sympify  # noqa: F401
from sympy_bela.geometry import Point, Point2D, Polygon, Segment2D  # noqa: F401
from sympy_bela.polys.polytools import LC, Poly, degree_list, gcd_list  # noqa: F401
from sympy_bela.simplify.simplify import nsimplify  # noqa: F401


def plot_polytope(poly):
    """Plot a 2-polytope."""
    from sympy_bela.plotting.plot import List2DSeries, Plot

    xl = [vertex.x for vertex in poly.vertices] + [poly.vertices[0].x]
    yl = [vertex.y for vertex in poly.vertices] + [poly.vertices[0].y]
    Plot(List2DSeries(xl, yl), axes="label_axes=True").show()


def plot_polynomial(expr):
    """Plot a polynomial in one or two variables."""
    from sympy_bela.plotting.plot import plot, plot3d

    (plot3d if len(expr.free_symbols) == 2 else plot)(expr)


polytope_integrate = _r._native_function(
    "intpoly.polytope_integrate", sys.modules[__name__]
)
decompose = _r._native_function("intpoly.decompose", sys.modules[__name__])
hyperplane_parameters = _r._native_function(
    "intpoly.hyperplane_parameters", sys.modules[__name__]
)
is_vertex = _r._native_function("intpoly.is_vertex", sys.modules[__name__])
best_origin = _r._native_function("intpoly.best_origin", sys.modules[__name__])
integration_reduction = _r._native_function(
    "intpoly.integration_reduction", sys.modules[__name__]
)
lineseg_integrate = _r._native_function(
    "intpoly.lineseg_integrate", sys.modules[__name__]
)
main_integrate = _r._native_function("intpoly.main_integrate", sys.modules[__name__])
main_integrate3d = _r._native_function(
    "intpoly.main_integrate3d", sys.modules[__name__]
)
norm = _r._native_function("intpoly.norm", sys.modules[__name__])
distance_to_side = _r._native_function(
    "intpoly.distance_to_side", sys.modules[__name__]
)
polygon_integrate = _r._native_function(
    "intpoly.polygon_integrate", sys.modules[__name__]
)
gradient_terms = _r._native_function("intpoly.gradient_terms", sys.modules[__name__])
intersection = _r._native_function("intpoly.intersection", sys.modules[__name__])
point_sort = _r._native_function("intpoly.point_sort", sys.modules[__name__])
left_integral2D = _r._native_function("intpoly.left_integral2D", sys.modules[__name__])
left_integral3D = _r._native_function("intpoly.left_integral3D", sys.modules[__name__])
cross_product = _r._native_function("intpoly.cross_product", sys.modules[__name__])
strip = _r._native_function("intpoly.strip", sys.modules[__name__])

integration_reduction_dynamic = _r._native_function(
    "intpoly.integration_reduction_dynamic", sys.modules[__name__]
)
