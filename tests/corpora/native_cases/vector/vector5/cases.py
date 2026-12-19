"""Checked native vector kinds: genuine systems, basis elements and fields."""

from _native_case_types import ST, E, M, T

C = ST("vector.coordsysrect.CoordSys3D", T("C"))
I = ST("vector.vector.BaseVector", 0, C)
J = ST("vector.vector.BaseVector", 1, C)
X = ST("vector.scalar.BaseScalar", 0, C)
V = ST(
    "vector.vector.VectorAdd",
    ST("vector.vector.VectorMul", 2, I),
    ST("vector.vector.VectorMul", 3, J),
)
XI = ST("vector.vector.VectorMul", X, I)
XJ = ST("vector.vector.VectorMul", X, J)
D = ST("vector.dyadic.BaseDyadic", I, J)
ZERO = ST("vector.vector.VectorZero")
ORIGIN = ST("vector.point.Point", T("C.origin"), ZERO)
P = ST("vector.point.Point", T("P"), I, ORIGIN)
Q = ST("vector.point.Point", T("Q"), V, ORIGIN)
LOCATED = ST("vector.coordsysrect.CoordSys3D", T("D"), None, C, I)
REGION = ST("vector.implicitregion.ImplicitRegion", (E("x"), E("y")), E("x**2+y**2-4"))
DEL = ST("vector.deloperator.Del")
CASES = [
    ("Vector.outer", [V, J], {}),
    ("Vector.magnitude", [V], {}),
    ("Vector.normalize", [V], {}),
    ("Vector.equals", [V, V], {}),
    ("Vector.equals", [V, I], {}),
    ("Vector.projection", [V, I], {}),
    ("Vector.projection", [V, I], {"scalar": True}),
    ("Vector.separate", [V], {}),
    ("Vector.to_matrix", [V, C], {}),
    ("Dyadic.to_matrix", [D, C], {}),
    ("vector.express", [V, C], {}),
    ("vector.express", [X, C], {"variables": True}),
    ("vector.directional_derivative", [X, I], {}),
    ("vector.laplacian", [X], {}),
    ("vector.is_conservative", [XI], {}),
    ("vector.is_conservative", [XJ], {}),
    ("vector.is_solenoidal", [XJ], {}),
    ("vector.scalar_potential", [I, C], {}),
    ("vector.scalar_potential_difference", [I, C, P, Q], {}),
    ("vector.matrix_to_vector", [M("((1,), (2,), (3,))"), C], {}),
    ("vector.matrix_to_vector", [E("ImmutableMatrix([1,2,3])"), C], {}),
    ("vector.matrix_to_vector", [[1, 2, 3, 4], C], {}),
    ("vector.orthogonalize", [V, J], {}),
    ("vector.orthogonalize", [V, J], {"orthonormal": True}),
    ("vector.gradient", [X], {}),
    ("vector.gradient", [X], {"doit": False}),
    ("vector.divergence", [XI], {}),
    ("vector.curl", [XJ], {}),
    ("vector.dot", [I, J], {}),
    ("vector.cross", [I, J], {}),
    ("Del.gradient", [DEL, X], {}),
    ("Del.gradient", [DEL, X], {"doit": True}),
    ("Del.dot", [DEL, XI], {"doit": True}),
    ("Del.cross", [DEL, XJ], {"doit": True}),
    ("Cross.doit", [ST("vector.vector.Cross", I, J)], {}),
    ("Dot.doit", [ST("vector.vector.Dot", I, I)], {}),
    ("Gradient.doit", [ST("vector.operators.Gradient", X)], {"deep": False}),
    ("Divergence.doit", [ST("vector.operators.Divergence", XI)], {}),
    ("Curl.doit", [ST("vector.operators.Curl", XJ)], {}),
    ("Laplacian.doit", [ST("vector.operators.Laplacian", X)], {}),
    ("Point.locate_new", [P, T("R"), J], {}),
    ("Point.express_coordinates", [Q, C], {}),
    ("CoordSys3D.locate_new", [C, T("R"), I], {}),
    ("CoordSys3D.scalar_map", [LOCATED, C], {}),
    ("CoordSys3D.orient_new_axis", [C, T("A"), E("pi/2"), J], {}),
    ("CoordSys3D.orient_new_body", [C, T("B"), E("pi/2"), 0, 0, T("123")], {}),
    ("CoordSys3D.orient_new_space", [C, T("S"), E("pi/2"), 0, 0, T("123")], {}),
    ("CoordSys3D.orient_new_quaternion", [C, T("Q"), 1, 0, 0, 0], {}),
    ("ImplicitRegion.singular_points", [REGION], {}),
    ("ImplicitRegion.regular_point", [REGION], {}),
    ("ImplicitRegion.multiplicity", [REGION, (2, 0)], {}),
    ("ImplicitRegion.multiplicity", [REGION, E("Point(2,0)")], {}),
]

CASES += [
    ("Vector.cross", [I, J], {}),
    ("Vector.cross", [I, D], {}),
    ("Dyadic.cross", [D, J], {}),
    ("Dyadic.dot", [D, I], {}),
    ("Dyadic.dot", [D, D], {}),
    ("Dyadic.dot", [D, 1], {}),
    ("vector.conic_coeff", [(E("x"), E("y")), E("2*x**2+3*x*y+4*y**2+5*x+6*y+7")], {}),
]
