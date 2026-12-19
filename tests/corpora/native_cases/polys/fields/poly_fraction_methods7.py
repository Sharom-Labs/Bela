"""Reference cases for shared fraction receiver methods."""

from _native_case_types import FG, X

CASES = [
    *[
        (name, [X("QQ(x,y)", expression)], {})
        for name in (
            "FracElement.__pos__",
            "FracElement.__neg__",
            "FracElement.__bool__",
        )
        for expression in ("0", "x/(y+1)")
    ],
    ("FracElement.parent", [X("QQ(x,y)", "x/(y+1)")], {}),
    ("_poly_element_copy", [X("QQ(x,y)", "x/(y+1)")], {}),
    ("_poly_element_copy", [X("ZZ(x)", "0")], {}),
    ("FracElement.to_poly", [X("ZZ(x,y)", "x+y")], {}),
    ("FracElement.to_poly", [X("QQ(x)", "1")], {}),
    ("FracElement.to_poly", [X("QQ(x,y)", "x/y")], {}),
    ("FracElement.set_field", [X("QQ(x)", "x/(x+1)"), FG("QQ", "x", "y")], {}),
    ("FracElement.set_field", [X("QQ(x,y)", "x/(y+1)"), FG("QQ", "y", "x")], {}),
    ("FracElement.set_field", [X("ZZ(x)", "x/(x+1)"), FG("QQ", "x")], {}),
    ("FracElement.set_field", [X("QQ(x)", "x/(x+1)"), FG("QQ", "x")], {}),
    ("FracElement.set_field", [X("QQ(x,y)", "x/(y+1)"), FG("QQ", "x")], {}),
]
