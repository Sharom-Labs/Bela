"""PRIVATE_FUNCTIONS: source static legacy inverse and gap helpers."""

from _native_case_types import E

CASES = [
    ("CoordSystem._inv_transf", [[E("x")], [E("2*x+1")]], {}),
    ("CoordSystem._inv_transf", [[E("x"), E("y")], [E("2*x+y"), E("x-y")]], {}),
    ("CoordSystem._inv_transf", [[E("x")], [E("x**2")]], {}),
    ("CoordSystem._inv_transf", [[E("x")], [E("0")]], {}),
    ("CoordSystem._inv_transf", [[], []], {}),
    ("CoordSystem._fill_gaps_in_transformations", [], {}),
]
