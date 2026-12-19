"""Genuine dimensional-system constructor fixtures for both adapters."""

from _native_case_types import ST, E, T


def dimension(name, symbol=None):
    return ST(
        "units.Dimension",
        T(name) if isinstance(name, str) else name,
        T(symbol) if symbol else None,
    )


L = dimension("length", "L")
TIME = dimension("time", "T")
V = dimension("velocity")
ZERO = dimension(1)
SYS = ST("units.DimensionSystem", [L, TIME], [V], {V: {L: 1, TIME: -1}})
CASES = [
    ("DimensionSystem.get_dimensional_dependencies", [SYS, V], {}),
    ("DimensionSystem.get_dimensional_dependencies", [SYS, T("length")], {}),
    (
        "DimensionSystem.get_dimensional_dependencies",
        [SYS, ZERO],
        {"mark_dimensionless": True},
    ),
    ("DimensionSystem.get_dimensional_dependencies", [SYS, dimension("unknown")], {}),
    ("DimensionSystem.equivalent_dims", [SYS, L, L], {}),
    ("DimensionSystem.equivalent_dims", [SYS, L, V], {}),
    ("DimensionSystem.is_dimensionless", [SYS, ZERO], {}),
    ("DimensionSystem.is_dimensionless", [SYS, V], {}),
    ("DimensionSystem.is_dimensionless", [SYS, 3], {}),
    ("Dimension.has_integer_powers", [V, SYS], {}),
    ("Dimension.has_integer_powers", [dimension("unknown"), SYS], {}),
]
for name in ["dim_can_vector", "dim_vector", "print_dim_base"]:
    for dim in [L, V, ZERO]:
        CASES.append(("DimensionSystem." + name, [SYS, dim], {}))

# The name is an actual expression here, not a textual function head.
FRACTIONAL = ST("units.Dimension", E("sqrt(length)"), None)
CASES += [
    ("Dimension.has_integer_powers", [FRACTIONAL, SYS], {}),
    ("DimensionSystem.get_dimensional_dependencies", [SYS, FRACTIONAL], {}),
]
