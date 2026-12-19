"""Public known-fact formulas, including default and explicit placeholders."""

from _native_case_types import E

CASES = [
    (name, args, kwargs)
    for name in ("get_known_facts", "get_number_facts", "get_matrix_facts")
    for args, kwargs in [([], {}), ([E("y")], {}), ([], {"x": E("2")})]
]
