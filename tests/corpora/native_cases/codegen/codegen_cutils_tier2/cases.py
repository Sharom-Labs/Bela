"""C source includes are retained from the printer's dependency state."""

from _native_case_types import C, E, T

CASES = [
    ("render_as_source_file", [E("x + 1")], {}),
    ("render_as_source_file", [E("sin(x)")], {}),
    ("render_as_source_file", [E("sqrt(x)")], {}),
    ("render_as_source_file", [E("log(x) + cos(x)")], {}),
    ("render_as_source_file", [E("Rational(2, 3)")], {}),
    (
        "render_as_source_file",
        [E("sin(x)")],
        {"Printer": C("printing.c.C89CodePrinter")},
    ),
    (
        "render_as_source_file",
        [E("sqrt(x)")],
        {"Printer": C("printing.c.C11CodePrinter")},
    ),
    ("render_as_source_file", [T("x + 1")], {}),
    ("render_as_source_file", [[E("x"), E("y")]], {}),
    ("render_as_source_file", [E("x")], {"settings": {T("precision"): 5}}),
    ("render_as_source_file", [E("x")], {"settings": False}),
    ("render_as_source_file", [E("x")], {"settings": {T("unknown_setting"): 1}}),
]
