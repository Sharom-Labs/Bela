"""PO1 public polynomial options, configuration and generator helpers."""

from _native_case_types import E, T

CASES = [
    ("_sort_gens", [(E("y"), E("x"), E("x2"), E("x1"))], {}),
    ("_sort_gens", [(E("x"), E("y"))], {"wrt": T("y")}),
    ("_unify_gens", [(E("x"),), (E("y"), E("x"))], {}),
    ("_analyze_gens", [((E("x"), E("y")),)], {}),
    ("_analyze_gens", [(E("x"), E("y"))], {}),
    ("_sort_factors", [([1, 2], [1])], {"multiple": False}),
    ("_sort_factors", [[([1, 2], 2), ([1], 3), ([1], 1)]], {}),
    ("allowed_flags", [{T("polys"): True}, [T("polys")]], {}),
    ("allowed_flags", [{T("polys"): True}, []], {}),
    ("set_defaults", [{T("field"): True}], {"expand": False}),
    ("set_defaults", [{T("defaults"): {T("field"): True}}], {"expand": False}),
    ("build_options", [{T("field"): True}], {}),
    ("build_options", [(), {T("modulus"): 5}], {}),
    ("build_options", [(E("x"),), {T("domain"): T("QQ")}], {}),
    ("query", [T("NO_SUCH_PO1_KEY")], {}),
    ("setup", [T("EEZ_NUMBER_OF_CONFIGS")], {}),
    ("poly_from_expr", [E("x + 1"), E("x")], {}),
    ("poly_from_expr", [E("x + 1"), E("x")], {"domain": T("QQ")}),
]
