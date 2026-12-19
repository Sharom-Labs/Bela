"""Symbol disambiguation uses the existing scope-aware engine kernel."""

from _native_case_types import ST, E

CASES = [
    ("disambiguate", [], {}),
    ("disambiguate", [E("x"), E("y")], {}),
    (
        "disambiguate",
        [E("Symbol('x', real=True)"), E("Symbol('x', positive=True)")],
        {},
    ),
    ("disambiguate", [ST("Symbol.as_dummy", E("x")), E("x")], {}),
    ("disambiguate", [E("x+y"), E("x-y")], {}),
    (
        "disambiguate",
        [E("Symbol('x', real=True)"), E("Symbol('x', positive=True)"), E("x_1")],
        {},
    ),
]
