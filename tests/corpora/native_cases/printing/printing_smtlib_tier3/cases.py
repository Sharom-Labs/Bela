"""SMT-LIB systems, typed tables, fixes and precise failures."""

from _native_case_types import RO, ST, C, E, T


def builtin(value):
    return ST("_obj_attr_get", value, T("__class__"))


CASES = [
    ("smtlib_code", [E(expression)], {})
    for expression in (
        "x",
        "x+1",
        "sin(x)",
        "Eq(x,1)",
        "And(x>0,y<1)",
        "Piecewise((x+1,x>0),(x,True))",
        "pi",
        "Rational(1,3)",
        "Float('1.2')",
        "True",
        "False",
        "I",
        "oo",
        "nan",
        "f(x)",
    )
]
CASES += [
    ("smtlib_code", [[E("x>0"), E("x<3")]], {}),
    ("smtlib_code", [E("sin(x)")], {"auto_assert": False, "auto_declare": False}),
    (
        "smtlib_code",
        [E("x+y")],
        {"symbol_table": {E("x"): builtin(1), E("y"): builtin(1.0)}},
    ),
    ("smtlib_code", [E("x")], {"symbol_table": {E("x"): builtin(True)}}),
    ("smtlib_code", [E("x")], {"known_types": {builtin(1.0): T("RealNumber")}}),
    ("smtlib_code", [E("pi*x")], {"known_constants": {E("pi"): T("PI")}}),
    ("smtlib_code", [E("sin(x)")], {"known_functions": {C("sin"): T("sine")}}),
    ("smtlib_code", [E("Eq(x,pi)")], {"precision": 8}),
    (
        "smtlib_code",
        [E("Eq(x,1)")],
        {
            "prefix_expressions": [T("; start"), E("x")],
            "suffix_expressions": [T("; end")],
        },
    ),
    ("smtlib_code", [E("Eq(x,1)")], {"prefix_expressions": [1, True]}),
    ("smtlib_code", [E("Eq(x,1)")], {"prefix_expressions": [None]}),
    ("smtlib_code", [E("Eq(x,1)")], {"prefix_expressions": [[1, 2]]}),
    ("smtlib_code", [T("x")], {}),
    ("smtlib_code", [None], {}),
    ("smtlib_code", [(E("x"), E("y"))], {}),
    ("smtlib_code", [E("x")], {"known_types": {builtin(True): T("Bool")}}),
    ("smtlib_code", [E("Eq(x,1)")], {"symbol_table": {E("x"): builtin(True)}}),
    ("smtlib_code", [E("x")], {"auto_assert": [], "auto_declare": []}),
    (
        "smtlib_code",
        [E("x")],
        {
            "symbol_table": {E("x"): C("Symbol")},
            "known_types": {C("Symbol"): T("Symbolic")},
        },
    ),
    (
        "smtlib_code",
        [E("x+1")],
        {
            "symbol_table": {E("x"): C("Symbol")},
            "known_types": {C("Symbol"): T("Symbolic")},
        },
    ),
    (
        "smtlib_code",
        [E("f(x)")],
        {
            "symbol_table": {
                ST("_obj_attr_get", E("f(x)"), T("func")): RO(
                    "types.SimpleNamespace", __args__=(builtin(1), builtin(1.0))
                )
            }
        },
    ),
    (
        "smtlib_code",
        [E("f(x)")],
        {
            "auto_declare": False,
            "symbol_table": {
                ST("_obj_attr_get", E("f(x)"), T("func")): RO(
                    "types.SimpleNamespace", __args__=()
                )
            },
        },
    ),
    (
        "smtlib_code",
        [E("f(x)")],
        {
            "known_functions": {
                ST("_obj_attr_get", E("f(x)"), T("func")): T("function_f")
            }
        },
    ),
    (
        "smtlib_code",
        [E("f(x)")],
        {"symbol_table": {ST("_obj_attr_get", E("f(x)"), T("func")): builtin(1)}},
    ),
]
