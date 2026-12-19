from _native_case_types import E

CASES = [
    ("get_contraction_structure", [E("x")], {}),
    ("get_contraction_structure", [E("x*y")], {}),
    ("get_contraction_structure", [E("x + y")], {}),
]
