"""Three-dimensional beams: real constructor state and retained native fields."""

from _native_case_types import B3, E, T

CASES = []
for name in (
    "polar_moment",
    "shear_force",
    "axial_force",
    "shear_stress",
    "axial_stress",
    "bending_moment",
    "torsional_moment",
    "slope",
    "deflection",
    "angular_deflection",
    "max_shear_force",
    "max_bending_moment",
    "max_bmoment",
):
    CASES.append(
        (
            f"Beam3D.{name}",
            [
                B3(
                    slope=[E("x"), 0, 0],
                    deflection=[E("x**2/2"), 0, 0],
                    angular=E("x/3"),
                )
            ],
            {},
        )
    )
for axis in ("x", "y", "z"):
    CASES.append(("Beam3D.apply_load", [B3(), 3, 1, 0, T(axis)], {}))
    CASES.append(("Beam3D.apply_moment_load", [B3(), 3, 1, -2, T(axis)], {}))
for kind in ("pin", "roller", "fixed"):
    CASES.append(("Beam3D.apply_support", [B3(), 2, T(kind)], {}))
CASES.extend(
    [
        (
            "Beam3D.solve_for_reaction_loads",
            [B3(singularity=[E("R*SingularityFunction(x,0,-1)"), 0, 0]), E("R")],
            {},
        ),
        ("Beam3D.solve_for_torsion", [B3(torsion={0: 3, 5: -3})], {}),
        ("Beam3D.solve_slope_deflection", [B3()], {}),
        (
            "Beam3D.max_deflection",
            [B3(slope=[E("5-2*x"), 0, 0], deflection=[E("x*(5-x)"), 0, 0])],
            {},
        ),
        ("Beam3D._max_shear_force", [B3(), T("y")], {}),
        ("Beam3D._max_bending_moment", [B3(), T("z")], {}),
        (
            "Beam3D._max_deflection",
            [B3(slope=[E("5-2*x"), 0, 0], deflection=[E("x*(5-x)"), 0, 0]), T("x")],
            {},
        ),
    ]
)
CASES.extend(
    [
        ("Beam3D.polar_moment", [B3(second_moment=[3, 4])], {}),
        ("Beam3D.solve_slope_deflection", [B3(second_moment=[3, 4])], {}),
    ]
)
