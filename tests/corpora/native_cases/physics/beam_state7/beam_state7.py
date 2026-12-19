"""Beam load mutations and curves use real owned boundary/history state."""

from _native_case_types import BS, T

CASES = [
    ("Beam.apply_load", [BS("0"), 3, 1, -1], {}),
    ("Beam.apply_load", [BS("0"), 3, 1, 0], {"end": 4}),
    (
        "Beam.remove_load",
        [BS("3*SingularityFunction(x,1,-1)", loads=[(3, 1, -1, None)]), 3, 1, -1],
        {},
    ),
    ("Beam.remove_load", [BS("0"), 3, 1, -1], {}),
]

for name in ("slope", "deflection"):
    for boundary in (
        {},
        {"slope": [(0, 0)]},
        {"deflection": [(0, 0), (5, 0)]},
        {"slope": [(0, 0)], "deflection": [(0, 0)]},
    ):
        CASES.append(
            (
                f"Beam.{name}",
                [BS("3*SingularityFunction(x,1,-1)", boundary=boundary)],
                {},
            )
        )
CASES.append(
    (
        "Beam.max_deflection",
        [
            BS(
                "3*SingularityFunction(x,0,-1)-3*SingularityFunction(x,5,-1)",
                boundary={"deflection": [(0, 0), (5, 0)]},
            )
        ],
        {},
    )
)

for name in ("slope", "deflection"):
    CASES.append(
        (
            f"Beam.{name}",
            [
                BS(
                    "3*SingularityFunction(x,1,-1)",
                    second_moment="Piecewise((3,x<=2),(5,x<=5))",
                    joined=True,
                    boundary={"slope": [(0, 0)], "deflection": [(0, 0)]},
                )
            ],
            {},
        )
    )

for kind in ("fixed", "pin", "roller"):
    CASES.append(("Beam.apply_support", [BS("0"), 2, T(kind)], {}))
for name in ("apply_rotation_hinge", "apply_sliding_hinge"):
    CASES.append((f"Beam.{name}", [BS("0"), 2], {}))
