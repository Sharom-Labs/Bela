"""Real owned unit configurations, not getter-only receivers."""

from _native_case_types import ST, T

LENGTH = ST("units.Dimension", T("owned_length"), None)
DIMENSIONS = ST("units.DimensionSystem", [LENGTH], [], {})
CASES = [
    (
        "UnitSystem.get_dimension_system",
        [
            ST(
                "units.UnitSystem",
                [],
                [],
                T("owned"),
                T("configuration"),
                DIMENSIONS,
                {},
            )
        ],
        {},
    ),
]

CASES += [
    (
        "DimensionSystem.extend",
        [DIMENSIONS, [ST("units.Dimension", T("owned_time"), None)]],
        {},
    ),
    (
        "DimensionSystem.extend",
        [
            DIMENSIONS,
            [],
            [ST("units.Dimension", T("owned_velocity"), None)],
            {ST("units.Dimension", T("owned_velocity"), None): {LENGTH: 1}},
        ],
        {},
    ),
]

Q = ST("units.Quantity", T("owned_query_unit"))
CONFIG = ST("units.UnitSystem", [Q], [], T("queries"), T(""), DIMENSIONS, {})
CASES += [
    ("UnitSystem.get_quantity_dimension", [CONFIG, Q], {}),
    ("UnitSystem.get_quantity_scale_factor", [CONFIG, Q], {}),
    ("UnitSystem.get_dimensional_expr", [CONFIG, Q], {}),
]
