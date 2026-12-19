"""Fortran modules over real code AST declarations and definitions."""

from _native_case_types import ST, C, E, T

F = ST("newtons_method_function", E("x**2 - 2"), E("x"))
G = ST("newtons_method_function", E("y**2 - 3"), E("y"))

CASES = [
    ("codegen.futils.render_as_module", [[], T("empty")], {}),
    ("codegen.futils.render_as_module", [[F], T("functions")], {}),
    ("codegen.futils.render_as_module", [[F, G], T("functions")], {}),
    (
        "codegen.futils.render_as_module",
        [
            [F],
            T("declared"),
            [
                ST(
                    "Variable.as_Declaration",
                    ST("Variable.deduced", C("Variable"), T("counter"), 3),
                )
            ],
        ],
        {},
    ),
    (
        "codegen.futils.render_as_module",
        [[F], T("free")],
        {"printer_settings": {T("standard"): 2003, T("source_format"): T("free")}},
    ),
    (
        "codegen.futils.render_as_module",
        [[F], T("old")],
        {"printer_settings": {T("standard"): 95, T("source_format"): T("free")}},
    ),
    (
        "codegen.futils.render_as_module",
        [[], T("unknown")],
        {"printer_settings": {T("unknown_setting"): True}},
    ),
    ("codegen.futils.render_as_module", [3, T("not_iterable")], {}),
    ("codegen.futils.render_as_module", [[], T("bad_declarations"), None], {}),
]
