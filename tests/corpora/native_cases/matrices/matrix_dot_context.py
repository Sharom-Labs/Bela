"""Matrix intermediate-simplification selector cases; contexts have a C client."""

from _native_case_types import E

CASES = [
    ("matrices.utilities.dotprodsimp", [], {}),
    ("matrices.utilities.dotprodsimp", [True, False], {}),
    ("matrices.utilities.dotprodsimp", [True], {"unknown": None}),
    ("_get_intermediate_simp_bool", [], {}),
    ("_get_intermediate_simp_bool", [True], {}),
    ("_get_intermediate_simp_bool", [E("x"), None], {}),
    ("_get_intermediate_simp_bool", [E("x"), True], {}),
    ("_get_intermediate_simp_bool", [E("x"), False], {}),
    ("_get_intermediate_simp_bool", [False, 1], {}),
]
