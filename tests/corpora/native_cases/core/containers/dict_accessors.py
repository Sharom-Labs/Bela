"""Symbolic dictionary accessors and mapping views."""

from _native_case_types import ST, E, T

KEY = T("sympy.core.containers.Dict")
FIXTURES = [
    ST("_obj_construct", KEY),
    ST("_obj_construct", KEY, (E("x"), 1), (E("y"), 2)),
    ST("_obj_construct", KEY, (E("y"), 2), (E("x"), 1)),
    ST("_obj_construct", KEY, (E("x"), 1), (E("x"), 2)),
    ST("_obj_construct", KEY, (E("x + 1"), (2, 3)), (E("z"), E("Rational(1, 2)"))),
]
CASES = [
    (f"Dict.{method}", [fixture], {})
    for method in ("items", "keys", "values")
    for fixture in FIXTURES
]

for key, default in (
    (E("x"), None),
    (E("z"), None),
    (E("z"), (3, 4)),
    (T("x"), 8),
    (None, 8),
    ((1, 2), 8),
    (3, 8),
):
    CASES.append(("Dict.get", [FIXTURES[1], key, default], {}))
CASES.append(("Dict.get", [ST("_obj_construct", KEY, ((1, 2), E("z"))), (1, 2)], {}))
CASES.append(("Dict.get", [FIXTURES[1], E("x")], {}))
