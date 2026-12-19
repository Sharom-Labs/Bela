"""Kern insertion, unary minus, powers, nested literals and malformed input."""

from _native_case_types import T

CASES = [
    ("kernS", [T(source)], {})
    for source in (
        "2*(x+y)",
        "3*(x+y+z)",
        "-(x+1)",
        "-2*(x+1)",
        "x*(y+z)",
        "2*(x+3*(y+z))",
        "(x+y)**(2*(z+1))",
        "2**(x+y)",
        "2*(x+y)+3*(z+w)",
        "-(x-(y+z))",
        "_*(x+y)",
        "_a+2*(x+y)",
        "2 * ( x + y )",
        "2*\x1c(x + y)",
        "[2*(x+y),3*(x+y)]",
        "(2*(x+y),3*(x+y))",
        "{2*(x+y),3*(x+y)}",
        "'2*(x+y)'",
        '"2*(x+y)"',
        "'a(b'",
        "2*(x+y",
        "x+y)",
        "sin(2*(x+y))",
        "[1,2,3]",
        "x+y",
        "42",
    )
]
CASES += [
    ("kernS", [values], {})
    for values in ([], [T("x+y"), T("2*(x+y)")], [T("(")], [T("("), T(")")])
]
CASES += [("kernS", [value], {}) for value in (2, None, True)]
CASES += [
    ("kernS", [T(source)], {})
    for source in ("{2*(x+y),2*(x+y)}", "[[2*(x+y)],(3*(x+y),)]", "{}", "{'a':1,'a':2}")
]
