"""UnitSystem operations over a general owner and live dictionaries."""

from _native_case_types import ST, E, T

D = ST("units.Dimension", T("unit_system10_length"), None)
DS = ST("units.DimensionSystem", [D], [], {})
Q = ST("units.Quantity", T("unit_system10_quantity"))
U = ST("units.UnitSystem", [Q], [], T("unit_system10"), T(""), DS, {})
EMPTY = ST("units.UnitSystem", [], [], T("unit_system10_empty"), T(""), DS, {})

CASES = [
    ("UnitSystem.__str__", [U], {}),
    ("UnitSystem.__repr__", [U], {}),
    ("UnitSystem.__init__", [EMPTY, []], {}),
    ("UnitSystem.__init__", [EMPTY, [Q]], {"name": T("unit_system10_init")}),
    (
        "UnitSystem.extend",
        [U, []],
        {"name": T("unit_system10_extended"), "dimension_system": DS},
    ),
    (
        "UnitSystem.extend",
        [U, [Q]],
        {
            "units": [Q],
            "name": T("unit_system10_extended2"),
            "dimension_system": DS,
            "derived_units": {D: Q},
        },
    ),
    ("UnitSystem.get_unit_system", [U], {}),
    ("UnitSystem.get_units_non_prefixed", [U], {}),
    ("UnitSystem.get_units_non_prefixed", [EMPTY], {}),
    ("UnitSystem._collect_factor_and_dimension", [U, 7], {}),
    ("UnitSystem._collect_factor_and_dimension", [U, D], {}),
    # Quantity collection consults the *default* system, not U. Its native
    # configured/empty-registry states are tested independently in Rust; do
    # not compare C's uninitialized namespace with Python's imported SI here.
]

for expression in ("x", "2*x", "x**2", "sin(x)", "Derivative(f(x), x)"):
    CASES.append(("UnitSystem._collect_factor_and_dimension", [U, E(expression)], {}))

for name in (
    "__str__",
    "__repr__",
    "extend",
    "get_units_non_prefixed",
    "_collect_factor_and_dimension",
):
    # Binding/receiver failures are exercised directly, not via an instance override.
    CASES.append(("UnitSystem." + name, [], {}))
