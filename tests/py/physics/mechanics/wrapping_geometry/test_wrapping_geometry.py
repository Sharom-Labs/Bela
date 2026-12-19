"""WrappingCylinder and WrappingSphere geometry: exact geodesic lengths and
end vectors, point_on_surface, and the same methods called unbound on
duck-typed geometries, against SymPy."""

import importlib
from types import SimpleNamespace

import pytest
from compat_imports import import_compat


def vector_cylinder(lib):
    """A radius-2 cylinder about N.k built from sympy.vector parts only."""
    root = import_compat(lib)
    vector = importlib.import_module(f"{lib}.vector")
    module = importlib.import_module(f"{lib}.physics.mechanics.wrapping_geometry")
    N = vector.CoordSys3D("N")

    class Point:
        def __init__(self, position):
            self.position = position

        def pos_from(self, other):
            return self.position - other.position

    class Cylinder:
        point = Point(0 * N.i)
        axis = N.k
        radius = root.Integer(2)

        def point_on_surface(self, point):
            relative = point.pos_from(self.point)
            normal = relative - relative.dot(self.axis) * self.axis
            return root.simplify(normal.dot(normal) - self.radius**2) == 0

        def geodesic_length(self, a, b):
            return module.WrappingCylinder.geodesic_length(self, a, b)

    return root, module, N, Point, Cylinder()


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("rise", [0, 3, -3])
def test_cylinder_tangents(lib, rise):
    root = import_compat(lib)
    mechanics = importlib.import_module(f"{lib}.physics.mechanics")
    N = mechanics.ReferenceFrame("N")
    O = mechanics.Point("O")
    P = O.locatenew("P", 2 * N.x)
    Q = O.locatenew("Q", 2 * N.y + rise * N.z)
    cylinder = mechanics.WrappingCylinder(2, O, N.z)
    first, second = cylinder.geodesic_end_vectors(P, Q)
    length = root.sqrt(root.pi**2 + rise**2)
    assert first == (root.pi * N.y + rise * N.z) / length
    assert second == (root.pi * N.x - rise * N.z) / length
    assert root.simplify(first.magnitude() - 1) == 0
    assert root.simplify(second.magnitude() - 1) == 0
    with pytest.raises(ValueError, match="coincident points P and P"):
        cylinder.geodesic_end_vectors(P, P)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("rise", [3, -3])
def test_cylinder_axial_tangents(lib, rise):
    mechanics = importlib.import_module(f"{lib}.physics.mechanics")
    N = mechanics.ReferenceFrame("N")
    O = mechanics.Point("O")
    P = O.locatenew("P", 2 * N.x)
    Q = O.locatenew("Q", 2 * N.x + rise * N.z)
    cylinder = mechanics.WrappingCylinder(2, O, N.z)
    first, second = cylinder.geodesic_end_vectors(P, Q)
    assert first == (1 if rise > 0 else -1) * N.z
    assert second == -first


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_unbound_cylinder_end_vectors_on_vector_geometry(lib):
    root, module, N, Point, cylinder = vector_cylinder(lib)
    for rise in (0, 3, -3):
        P, Q = Point(2 * N.i), Point(2 * N.j + rise * N.k)
        first, second = module.WrappingCylinder.geodesic_end_vectors(cylinder, P, Q)
        length = root.sqrt(root.pi**2 + rise**2)
        assert first == (root.pi * N.j + rise * N.k) / length
        assert second == (root.pi * N.i - rise * N.k) / length
    P, Q = Point(2 * N.i), Point(2 * N.i + 3 * N.k)
    with pytest.raises(TypeError, match="A Vector must be supplied"):
        module.WrappingCylinder.geodesic_end_vectors(cylinder, P, Q)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("rise", [0, 3])
def test_cylinder_geodesic_lengths(lib, rise):
    root = import_compat(lib)
    mechanics = importlib.import_module(f"{lib}.physics.mechanics")
    N = mechanics.ReferenceFrame("N")
    origin = mechanics.Point("O")
    first = origin.locatenew("P", 2 * N.x)
    second = origin.locatenew("Q", 2 * N.y + rise * N.z)
    cylinder = mechanics.WrappingCylinder(2, origin, N.z)
    assert cylinder.geodesic_length(first, second) == root.sqrt(root.pi**2 + rise**2)
    assert cylinder.geodesic_length(second, first) == root.sqrt(
        9 * root.pi**2 + rise**2
    )
    invalid = origin.locatenew("bad", 3 * N.x)
    with pytest.raises(ValueError, match="does not lie on the surface"):
        cylinder.geodesic_length(first, invalid)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_unbound_cylinder_geodesic_length_on_vector_geometry(lib):
    root, module, N, Point, cylinder = vector_cylinder(lib)
    for a, b, expected in (
        (2 * N.i, 2 * N.j, root.pi),
        (2 * N.i, 2 * N.j + 3 * N.k, root.sqrt(root.pi**2 + 9)),
        (2 * N.j, 2 * N.i, 3 * root.pi),
    ):
        actual = module.WrappingCylinder.geodesic_length(cylinder, Point(a), Point(b))
        assert actual == expected


@pytest.mark.parametrize("root", ["sympy", "sympy_bela"])
@pytest.mark.parametrize(
    "axis,radius,expected", [(0, 3, True), (0, 4, False), (1, 0, True)]
)
def test_unbound_cylinder_point_on_surface_on_matrices(root, axis, radius, expected):
    api = import_compat(root)
    module = importlib.import_module(root + ".physics.mechanics.wrapping_geometry")
    point = SimpleNamespace(pos_from=lambda center: api.ImmutableDenseMatrix([[3]]))
    cylinder = SimpleNamespace(
        point=None,
        axis=api.ImmutableDenseMatrix([[axis]]),
        radius=api.ImmutableDenseMatrix([[radius]]),
    )
    assert module.WrappingCylinder.point_on_surface(cylinder, point) is expected


@pytest.mark.parametrize("geometry", ["cylinder", "sphere"])
@pytest.mark.parametrize("distance", [0, 2, 3, "x"])
def test_point_on_surface(geometry, distance):
    outcomes = []
    for root in ("sympy", "sympy_bela"):
        api = import_compat(root)
        me = importlib.import_module(root + ".physics.mechanics")
        frame = me.ReferenceFrame("N")
        center = me.Point("O")
        radial = api.Symbol("x") if distance == "x" else distance
        if geometry == "cylinder":
            point = center.locatenew("P", radial * frame.x + 7 * frame.z)
            shape = me.WrappingCylinder(2, center, frame.z)
        else:
            point = center.locatenew("P", radial * frame.x)
            shape = me.WrappingSphere(2, center)
        outcomes.append(shape.point_on_surface(point))
    assert outcomes == [distance == 2, distance == 2]


@pytest.mark.parametrize("coordinates", [(1, 0, 0), (0, 1, 0), (-1, 0, 0), (2, 0, 0)])
def test_sphere_geodesics(coordinates):
    outcomes = []
    for root in ("sympy", "sympy_bela"):
        api = import_compat(root)
        me = importlib.import_module(root + ".physics.mechanics")
        frame = me.ReferenceFrame("N")
        center = me.Point("O")
        first = center.locatenew("A", frame.x)
        x, y, z = coordinates
        second = center.locatenew("B", x * frame.x + y * frame.y + z * frame.z)
        sphere = me.WrappingSphere(1, center)
        result = []
        for name in ("geodesic_length", "geodesic_end_vectors"):
            try:
                value = getattr(sphere, name)(first, second)
                if isinstance(value, tuple):
                    value = tuple(
                        tuple(v.dot(axis) for axis in (frame.x, frame.y, frame.z))
                        for v in value
                    )
                result.append(str(value))
            except ValueError as error:
                result.append((type(error).__name__, str(error)))
        outcomes.append(result)
        assert sphere.geodesic_length(first, first) == api.Integer(0)
    assert outcomes[0] == outcomes[1]
