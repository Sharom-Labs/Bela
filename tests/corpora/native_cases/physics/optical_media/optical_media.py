"""Scalar and genuine-medium optical formula fixtures, without fake heads."""

from _native_case_types import ST, E

N = ST("optics.MediumN", E("glass"), E("Rational(3,2)"))
PP = ST("optics.MediumPP", E("material"), E("Rational(1,299792458**2)"), E("4"))
CASES = [
    ("brewster_angle", [1, E("Rational(3,2)")], {}),
    ("brewster_angle", [E("n1"), E("n2")], {}),
    ("brewster_angle", [1, N], {}),
    ("brewster_angle", [N, PP], {}),
    ("critical_angle", [2, 1], {}),
    ("critical_angle", [1, 2], {}),
    ("critical_angle", [N, 1], {}),
    ("critical_angle", [PP, N], {}),
    ("fresnel_coefficients", [E("pi/6"), 1, 2], {}),
    ("fresnel_coefficients", [0, N, 1], {}),
    ("fresnel_coefficients", [E("pi/6"), PP, N], {}),
    ("lens_makers_formula", [E("Rational(3,2)"), 1, 10, -10], {}),
    ("lens_makers_formula", [1.5, 1, 10, -10], {"d": 2}),
    ("lens_makers_formula", [N, 1, 10, -10], {}),
    ("lens_makers_formula", [PP, N, E("r"), E("-r")], {"d": E("d")}),
    ("lens_makers_formula", [E("n"), 1, 0, 10], {}),
]

RAY = E("Ray3D(Point3D(0, 0, 0), Point3D(1, 1, 0))")
NORMAL = E("Ray3D(Point3D(0, 0, 0), Point3D(0, 1, 0))")
for operation in ("refraction_angle",):
    CASES += [
        (operation, [0, 1, 2], {}),
        (operation, [0.3, 1, N], {}),
        (operation, [E("pi/6"), 1, 2], {}),
        (operation, [[1, 1, 0], 1, 2], {"normal": [0, 1, 0]}),
        (operation, [(1, 1, 0), 1, 2], {"normal": (0, 1, 0)}),
        (operation, [RAY, 1, 2], {"normal": NORMAL}),
        (
            operation,
            [RAY, 1, 2],
            {"plane": E("Plane(Point3D(0,0,0), normal_vector=(0,1,0))")},
        ),
        (operation, [E("pi/2"), 1, 2], {}),
    ]
