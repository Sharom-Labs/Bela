"""Native beam state and curves, with no Python default mathematics."""

from _native_case_types import BS, E

CASES = [
    (f"Beam.{method}", [beam], {})
    for method in ("shear_force", "bending_moment", "shear_stress")
    for beam in (BS(), BS(E("3*SingularityFunction(x, 1, -1)")))
]

CASES.append(
    (
        "Beam.point_cflexure",
        [BS(E("3*SingularityFunction(x,0,-1) - 6*SingularityFunction(x,2,-1)"))],
        {},
    )
)

for method in ("max_shear_force", "max_bmoment"):
    CASES.append(
        (
            f"Beam.{method}",
            [BS(E("3*SingularityFunction(x,0,-1)-3*SingularityFunction(x,5,-1)"))],
            {},
        )
    )
