"""Source helper errors and binding; real C/Python systems cover equation math."""

from _native_case_types import E

CASES = [
    ("_f_list_parser", [[], None], {}),
    ("_f_list_parser", [None, None], {}),
    ("_f_list_parser", [[[E("x"), E("y")]], None], {}),
    ("_f_list_parser", [[[]], None], {}),
    ("_f_list_parser", [[[None]], None], {}),
    ("_f_list_parser", [[[None, None, None]], None], {}),
    ("_f_list_parser", [[None], None], {}),
    ("_f_list_parser", [], {}),
    ("_f_list_parser", [None], {}),
    ("LagrangesMethod.form_lagranges_equations", [], {}),
    ("LagrangesMethod.form_lagranges_equations", [None], {}),
    ("LagrangesMethod.form_lagranges_equations", [None, None], {}),
    ("LagrangesMethod.form_lagranges_equations", [None], {"unknown": True}),
]
