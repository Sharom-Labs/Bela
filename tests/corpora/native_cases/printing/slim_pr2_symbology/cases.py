"""PR2 public symbology cases; internal table/modifier packets have direct parity tests."""
from _native_case_types import T

CASES = [
    ("slim_pr2.pretty.pretty_try_use_unicode", [], {}),
    ("slim_pr2.pretty.pretty_use_unicode", [], {}),
    ("slim_pr2.pretty.xobj", [T("|"), 1], {}),
    ("slim_pr2.pretty.xobj", [T("("), 4], {}),
    ("slim_pr2.pretty.xobj", [T("|"), 0], {}),
    ("slim_pr2.pretty.vobj", [T("{"), 5], {}),
    ("slim_pr2.pretty.hobj", [T("-"), 4], {}),
    ("slim_pr2.pretty.xsym", [T("==")], {}),
    ("slim_pr2.pretty.pretty_atom", [T("Pi"), T("pi")], {}),
    ("slim_pr2.pretty.pretty_symbol", [T("alpha_12")], {}),
    ("slim_pr2.pretty.annotated", [T("F")], {}),
    ("slim_pr2.pretty.is_combining", [T("\u0302")], {}),
    ("slim_pr2.pretty.is_combining", [T("")], {}),
    ("slim_pr2.pretty.center_accent", [T("abcd"), T("\u0302")], {}),
    ("slim_pr2.pretty.line_width", [T("x\u0302y")], {}),
    ("slim_pr2.pretty.is_subscriptable_in_unicode", [T("123")], {}),
    ("slim_pr2.pretty.center_pad", [2, 7], {"fillchar": T("--")}),
    ("slim_pr2.pretty.center_pad", [4, 2], {}),
    ("slim_pr2.pretty.center", [T("x\u0302"), 6], {"fillchar": T("ab")}),
]
